//! Keeps track of connected controllers and their slots.
//!
//! Call [`ControllerManager::poll`] periodically (about once a second) from a
//! background thread: it notices new and removed controllers and starts or
//! stops their I/O threads. Slots stay packed: when a controller leaves, the
//! ones after it move down (controller 3 becomes 2), and a new controller
//! takes the next number. A controller that only drops for a moment (it is
//! back by the next poll) keeps its number.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use dualbridge_core::output::OutputState;
use serde::Serialize;

use crate::runtime::{ControllerHandle, ControllerShared, InputSink};
use crate::{DeviceInfo, HidBackend, HidResult};

/// Maximum number of controllers handled at once.
pub const MAX_SLOTS: usize = 8;

/// A controller that could not be opened is tried again on each of the next
/// polls this many times: right after it appears (or after Windows restarts
/// it) it is often just not ready yet.
const QUICK_RETRIES: u32 = 3;
/// After that, it is only tried again every so many polls.
const SLOW_RETRY_EVERY: u32 = 5;

/// Something that changed during a [`ControllerManager::poll`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ManagerEvent {
    /// `slot` is 1-based.
    Connected {
        slot: u8,
        info: DeviceInfo,
    },
    Disconnected {
        slot: u8,
        info: DeviceInfo,
    },
    /// Another connection (USB or Bluetooth) of a controller that is already
    /// in use. It is not used, but should be hidden from games too.
    Duplicate {
        info: DeviceInfo,
    },
    /// No free slot for this controller.
    NoFreeSlot {
        info: DeviceInfo,
    },
    /// The controller was found but could not be opened.
    OpenFailed {
        info: DeviceInfo,
        error: String,
    },
}

/// Builds what a new controller needs: the sink for its input reports and its
/// first output state (lighting). Called with the 1-based slot number, once
/// the controller was opened and answers: a sink usually plugs in a virtual
/// controller, which must not come and go for a device that cannot be used.
pub trait ControllerFactory: Send {
    fn create(&mut self, info: &DeviceInfo, slot: u8) -> (Box<dyn InputSink>, OutputState);
}

impl<F> ControllerFactory for F
where
    F: FnMut(&DeviceInfo, u8) -> (Box<dyn InputSink>, OutputState) + Send,
{
    fn create(&mut self, info: &DeviceInfo, slot: u8) -> (Box<dyn InputSink>, OutputState) {
        self(info, slot)
    }
}

struct Slot {
    handle: ControllerHandle,
}

pub struct ControllerManager<B: HidBackend> {
    backend: B,
    factory: Box<dyn ControllerFactory>,
    slots: [Option<Slot>; MAX_SLOTS],
    /// Paths that failed to open, with the polls since: they are not
    /// reported again, and after a few tries not retried on every poll.
    failed: HashMap<String, u32>,
    /// Other connections of controllers already in use (paths).
    duplicates: HashSet<String>,
}

impl<B: HidBackend> ControllerManager<B> {
    pub fn new(backend: B, factory: impl ControllerFactory + 'static) -> Self {
        ControllerManager {
            backend,
            factory: Box::new(factory),
            slots: Default::default(),
            failed: HashMap::new(),
            duplicates: HashSet::new(),
        }
    }

    /// Detects connected and disconnected controllers.
    pub fn poll(&mut self) -> HidResult<Vec<ManagerEvent>> {
        let mut events = Vec::new();
        let devices = self.backend.enumerate()?;

        // Drop controllers whose threads ended or that are no longer listed,
        // remembering who was in which slot (0-based).
        let mut left: Vec<(usize, String)> = Vec::new();
        let mut stayed: Vec<usize> = Vec::new();
        for (i, entry) in self.slots.iter_mut().enumerate() {
            let gone = match entry {
                Some(s) => {
                    let shared = s.handle.shared();
                    !shared.is_connected() || !devices.iter().any(|d| d.path == shared.info.path)
                }
                None => continue,
            };
            if !gone {
                stayed.push(i);
                continue;
            }
            let slot = entry.take().unwrap();
            let info = slot.handle.shared().info.clone();
            slot.handle.stop();
            left.push((i, info.identity().to_string()));
            events.push(ManagerEvent::Disconnected {
                slot: i as u8 + 1,
                info,
            });
        }
        if !left.is_empty() {
            self.compact();
        }
        self.failed
            .retain(|path, _| devices.iter().any(|d| &d.path == path));
        self.duplicates
            .retain(|path| devices.iter().any(|d| &d.path == path));

        // A controller that dropped and is listed again already (a quick
        // replug, Windows restarting the device, a switch from Bluetooth to
        // the cable) takes its place back, ahead of everyone who used to be
        // after it: players keep their numbers through a hiccup.
        let was_in = |d: &DeviceInfo| {
            left.iter()
                .find(|(_, identity)| identity == d.identity())
                .map(|(slot, _)| *slot)
        };
        let (mut back, new): (Vec<_>, Vec<_>) =
            devices.into_iter().partition(|d| was_in(d).is_some());
        back.sort_by_key(|d| was_in(d));
        for info in back {
            let Some(was) = was_in(&info) else { continue };
            // `stayed` lists, slot by slot, where the connected ones were.
            let position = stayed.iter().filter(|&&i| i < was).count();
            if self.connect(info, Some(position), &mut events) {
                stayed.insert(position, was);
            }
        }
        // New controllers take the next free slots.
        for info in new {
            self.connect(info, None, &mut events);
        }
        Ok(events)
    }

    /// Starts a listed device, unless it is in use already or failed to open
    /// recently. It goes to slot index `position`, moving the controllers
    /// from there up by one, or with `None` to the first free slot. Returns
    /// whether it is connected now.
    fn connect(
        &mut self,
        info: DeviceInfo,
        position: Option<usize>,
        events: &mut Vec<ManagerEvent>,
    ) -> bool {
        let mut same_path = false;
        let mut same_controller = false;
        for s in self.slots.iter().flatten() {
            let i = &s.handle.shared().info;
            same_path |= i.path == info.path;
            same_controller |= i.identity() == info.identity();
        }
        if same_path {
            return false;
        }
        if same_controller {
            // The same controller on USB and Bluetooth at once: keep the
            // connection already in use.
            if self.duplicates.insert(info.path.clone()) {
                events.push(ManagerEvent::Duplicate { info });
            }
            return false;
        }
        // Retry a failing device at once a few times, then only every few
        // polls.
        if let Some(n) = self.failed.get_mut(&info.path) {
            *n += 1;
            if *n > QUICK_RETRIES && *n % SLOW_RETRY_EVERY != 0 {
                return false;
            }
        }
        // Slots are packed: the first free one is right after the last
        // controller.
        let Some(free) = self.slots.iter().position(Option::is_none) else {
            events.push(ManagerEvent::NoFreeSlot { info });
            return false;
        };
        let index = position.map_or(free, |p| p.min(free));
        let slot_number = index as u8 + 1;
        let started = ControllerHandle::open(&mut self.backend, info.clone()).and_then(|opened| {
            let (sink, output) = self.factory.create(&info, slot_number);
            opened.start(sink, output)
        });
        match started {
            Ok(handle) => {
                self.failed.remove(&info.path);
                // Make room: the controllers from `index` move up by one.
                self.slots[index..=free].rotate_right(1);
                self.slots[index] = Some(Slot { handle });
                events.push(ManagerEvent::Connected {
                    slot: slot_number,
                    info,
                });
                true
            }
            Err(e) => {
                let first_failure = !self.failed.contains_key(&info.path);
                self.failed.entry(info.path.clone()).or_insert(0);
                if first_failure {
                    events.push(ManagerEvent::OpenFailed {
                        info,
                        error: e.to_string(),
                    });
                }
                false
            }
        }
    }

    /// Moves controllers down to fill the gaps left by disconnected ones.
    fn compact(&mut self) {
        let remaining: Vec<Slot> = self.slots.iter_mut().filter_map(Option::take).collect();
        for (i, slot) in remaining.into_iter().enumerate() {
            self.slots[i] = Some(slot);
        }
    }

    /// Other connections of controllers already in use (see
    /// [`ManagerEvent::Duplicate`]).
    pub fn duplicate_paths(&self) -> impl Iterator<Item = &String> {
        self.duplicates.iter()
    }

    /// Connected controllers with their 1-based slot numbers.
    pub fn controllers(&self) -> impl Iterator<Item = (u8, &Arc<ControllerShared>)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|s| (i as u8 + 1, s.handle.shared())))
    }

    /// The controller in a 1-based slot.
    pub fn get(&self, slot: u8) -> Option<&Arc<ControllerShared>> {
        let i = (slot as usize).checked_sub(1)?;
        self.slots.get(i)?.as_ref().map(|s| s.handle.shared())
    }

    /// Swaps two 1-based slots. Returns `false` if a slot number is out of
    /// range.
    pub fn swap_slots(&mut self, a: u8, b: u8) -> bool {
        let (Some(a), Some(b)) = ((a as usize).checked_sub(1), (b as usize).checked_sub(1)) else {
            return false;
        };
        if a >= MAX_SLOTS || b >= MAX_SLOTS {
            return false;
        }
        self.slots.swap(a, b);
        // Swapping with an empty slot must not leave a gap.
        self.compact();
        true
    }

    /// Stops every controller.
    pub fn shutdown(&mut self) {
        for s in self.slots.iter_mut() {
            if let Some(s) = s.take() {
                s.handle.stop();
            }
        }
    }
}

impl<B: HidBackend> Drop for ControllerManager<B> {
    fn drop(&mut self) {
        self.shutdown();
    }
}
