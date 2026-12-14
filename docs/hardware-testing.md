# Hardware test checklist

Development and CI run without controllers, so these checks are done by hand
on the installers built by the "Installers" workflow (Actions tab → latest run
→ Artifacts). Please report results in an issue with your controller model,
connection (USB / Bluetooth), and OS version.

## Install (Windows)

- [ ] The `.exe` installer runs (click "More info → Run anyway" on the
      SmartScreen warning).
- [ ] It offers to install ViGEmBus when missing, and ViGEmBus installs.
- [ ] It offers HidHide; installing it works (may need a restart).
- [ ] The first-run assistant opens and shows the driver as installed.

## Updates
- [ ] With a newer release published on GitHub, the "new version" banner appears a few seconds after start; "Install" downloads it, Windows asks for administrator permission, the installer only shows a progress bar, and the new version starts by itself afterwards
- [ ] Answering "No" to that permission prompt keeps DualBridge open, with a message and the banner still there; "Install" works again
- [ ] Settings > About > "Check now" says "up to date" on the latest version

## Bluetooth pairing (Windows)

- [ ] Controllers > Pair, controller in pairing mode (fast flashing), Search:
      it shows up under "Found nearby" with the right model, within ~6 s.
- [ ] "Pair": no Windows window or notification asks anything; the
      controller connects by itself and gets a card a few seconds later.
- [ ] DualShock 4, DualSense and Pro Controller all pair this way.
- [ ] A controller not in pairing mode: "Pair" reports it did not accept.
- [ ] "Forget" (two clicks) removes it from Windows' Bluetooth devices; it
      can then be paired again.
- [ ] No Bluetooth adapter, or Bluetooth off: a clear message, no crash.

## Connection

For each of DualShock 4 (v1 / v2) and DualSense (and Edge if available):

- [ ] USB: the controller appears within a second or two, with the right
      model and "USB".
- [ ] Bluetooth: same, with "Bluetooth".
- [ ] Unplug / turn off: the card disappears; plugging back gives the same slot.
- [ ] Two or more controllers at once get slots 1, 2, 3... and different colors.
- [ ] Swapping slots with the arrows works.
- [ ] While one controller is in use, connecting another one (a Switch Pro
      Controller especially, its setup takes a second or two) does not freeze
      the first one's animated lightbar or the live view, and the window
      stays responsive.

- [ ] "Switch off" on a Bluetooth DS4 / DualSense turns it off and it leaves the app; "Switch all off" (page and tray menu) does every wireless one; the button is disabled on USB
- [ ] Battery saver turns every lightbar off (and back on); "switch off after N minutes" switches an untouched Bluetooth controller off, not one in use
- [ ] With DS4Windows (or DSX) running, the red warning appears within a few seconds and goes away once it is closed

## Input

- [ ] The live view shows a photo of the right model, and it matches sticks,
      triggers, buttons, D-pad and touchpad fingers: each press lights the
      button it belongs to, and a stick pushed up moves up.
- [ ] On the photo, the light bar has the color of the real one (DualSense:
      the strips beside the touchpad; DualShock 4: a glow behind the top edge).
- [ ] Bluetooth reports are "full" (gyro moves, battery shows a real value).
- [ ] Battery percentage and charging icon are plausible.
- [ ] Windows "Set up USB game controllers" (`joy.cpl`) shows an Xbox 360
      controller that follows the PlayStation controller.
- [ ] A game using XInput works; vibration from the game reaches the controller.
- [ ] With HidHide installed (exclusive mode is on by default), games no
      longer see the PlayStation controller: in a game that supports both
      kinds (Brawlhalla, for example) each player gets exactly one controller.
- [ ] Windows asks for administrator permission once when a new controller
      connects, and not again on the next launch.
- [ ] Turning exclusive mode off makes the PlayStation controller visible again.
- [ ] The latency shown on the card stays well under 1 ms on average.
- [ ] "Sharp directions" on the left stick: in Brawlhalla, side attacks while running never come out as down attacks; diagonals only at real diagonals; nothing below the push threshold
- [ ] Rapid trigger (on by default with sharp directions): a small push already moves; easing off releases; re-tapping side without going back to center dashes in Brawlhalla; no inputs from a resting stick

## Input history

- [ ] The history button on a card shows the last inputs, newest on top:
      direction arrows for the stick and the D-pad, and the buttons with
      their own names (✕ ○ □ △ on PlayStation, B A Y X on the Pro Controller).
- [ ] A button tapped once lasts a few frames; holding it counts up live.
- [ ] Brawlhalla: a quick "down + light attack" shows the down arrow and the
      button on the same row or two consecutive rows, as pressed.
- [ ] The latency shown on the card does not change with the history open.

## Mouse mode (Windows)

- [ ] On a DualShock 4 or DualSense card, "Mouse mode" lights up; one finger
      on the touchpad moves the pointer smoothly, two fingers scroll (the page
      follows the fingers), pressing the touchpad left-clicks, pressing it
      with two fingers right-clicks, and holding the click while moving drags.
- [ ] Meanwhile games don't get the touchpad click; turning mouse mode off
      gives it back. The Pro Controller has no "Mouse mode" button.
- [ ] Settings > Mouse mode > Pointer speed changes the speed right away.
- [ ] Mouse mode is still on after reconnecting the controller and after
      restarting DualBridge.
- [ ] The latency shown on the card does not change with mouse mode on.

## Press counter

- [ ] The target button on a card, then "Press it to pick it": the next
      button pressed on that controller is the one counted (presses on
      another controller don't count).
- [ ] Every press counts once, even very fast taps; presses per second and
      the best follow; "Reset" and "Other button" work.
- [ ] Counting goes on while the card shows the controller or the history
      (a dot on the target button).

## Smart vibrations

- [ ] Profiles > Vibration, style "Fighting": cross gives a light tap, square
      a knock, holding circle hums more and more and hits on release; three
      quick hits in a row feel stronger.
- [ ] "Shooter": holding R2 rattles like a burst. "Racing": R2 hums with the
      trigger's travel and surges when pressed quickly.
- [ ] "Automatic": with Brawlhalla in the foreground, Profiles > Vibration
      shows "Brawlhalla, recognized by DualBridge, Fighting" and the fighting
      effects play; with no game in front, nothing extra vibrates.
- [ ] A Steam game DualBridge does not know (a racing or shooter game) gets
      its genre from its Steam tags ("Genre from its Steam tags"); a game from
      another store shows its real name, read from the program or its folder
      (not a file name like "CozyFarm-Win64-Shipping").
- [ ] Browsers, Discord, Spotify, VS Code, Notion and the like never show up
      as a game, not even after playing with a controller in them.
- [ ] Learning: in a fighting game, mash one button and hold another for a
      while; after a minute of play the "learning" bar moves, and the button
      mashed punches while the one held charges ("Adapted" next to them).
      "Relearn" starts over at 0 %.
- [ ] Profiles > Vibration > Games played lists the games played (the one in
      front marked "Playing"); changing a game's vibrations there applies at
      once; "Forget this game" needs two clicks.
- [ ] Quit DualBridge, start it again: the games played and what was learned
      are still there (`games.json` next to `settings.json`).
- [ ] The game's own vibration still comes through and adds to the actions';
      "Make faint vibrations felt" makes a light in-game rumble noticeable.
- [ ] Felt on a DualShock 4, a DualSense (USB and Bluetooth) and a Pro
      Controller.
- [ ] The latency shown on the card does not change with smart vibrations on.

## Lighting

- [ ] The lightbar follows each effect (solid, breathing, rainbow, cycle,
      strobe, battery, off) and the brightness slider.
- [ ] DualSense: the blue startup light is replaced by our color; player LEDs
      show the slot number; the mic LED toggles with the mute button.
- [ ] Low-battery warning pulses red below the threshold.
- [ ] A steady color (not animated) shows right after connecting over
      Bluetooth, every time (the first output report is sent again if the
      controller refuses it).
- [ ] DualSense: a very short tap on the mute button still toggles the mic LED.

## Alerts on the controller

- [ ] At 15 % battery (on battery), the controller flashes orange twice and
      vibrates twice, once; at 5 %, three red flashes and vibrations.
- [ ] Charging until full: the controller glows green once (no vibration).
- [ ] A controller that drops (battery empty, out of range): the others
      flash twice in its color and the app says which one left. Switching it
      off from the app shows nothing.
- [ ] With "Vibrate" off, alerts only flash.

## Party mode

- [ ] "Draw teams": every controller flashes three times in its team's color
      and vibrates briefly; then it stays in that color.
- [ ] With the battery saver on, team colors still show; turning party mode
      off brings the usual lighting (or the saver's lights off) back.
- [ ] "Win": the winning team's controllers flash a fast rainbow and vibrate
      twice; the others don't change.
- [ ] Switch Pro Controller: its player LEDs flash during the draw and a win.

## Phones as controllers (Windows)

- [ ] "Let phones join" (Party page): Windows asks to allow DualBridge on
      private networks; once allowed, the QR code and the link show.
- [ ] An Android phone and an iPhone on the same Wi-Fi open the page by
      scanning the QR code; after "Play" and turning the phone sideways, a
      new Xbox controller appears in Windows (`joy.cpl`) and in a game.
- [ ] Buttons, triggers and the stick work in a game (Brawlhalla) with an
      acceptable delay; a finger sliding from A to B presses B; very quick
      taps still count.
- [ ] Game vibration makes an Android phone vibrate ("Buzz" on), and stops
      with the game's. (iPhone browsers cannot vibrate.)
- [ ] The stick rests under the left thumb and comes under it wherever it
      lands in the left half; full tilt needs only a short slide.
- [ ] D-pad mode: tapping an arm presses it at once; landing elsewhere and
      sliding gives directions, diagonals only at real diagonals.
- [ ] A, B, X, Y and RB/RT are within reach of the right thumb without
      moving the hand; "Size" S, M and L all fit the screen.
- [ ] Up to 4 phones play at once; a 5th is told the game is full.
- [ ] Reloading the page, or a short Wi-Fi drop: the phone comes back as the
      same player (same team), and the old connection doesn't linger.
- [ ] "Remove" sends a phone back to its join screen and its Xbox controller
      disappears; "Stop" lets every phone go. A phone that is locked for more
      than 5 seconds is let go too.
- [ ] Party mode: phones are in the players list and the draw; their screen
      flashes their team's color, and a fast rainbow when their team wins.
- [ ] A QR code from before "Stop" shows "Link expired".
- [ ] On a Wi-Fi network Windows calls "Public", phones cannot connect until
      it is set to "Private" (or DualBridge is allowed on public networks).

## DualSense extras

- [ ] Adaptive trigger effects (resistance, gun trigger, vibration) are felt
      on L2/R2 over USB and Bluetooth.

## Switch Pro Controller
- [ ] Detected over USB and over Bluetooth (pairing: hold the sync button on top)
- [ ] USB: the controller is used over the cable (handshake), not Bluetooth; plugging it in while paired shows one controller, not two
- [ ] Sticks centered at rest and reaching the edges (calibration read from the controller)
- [ ] Buttons by position: bottom (B) = Xbox A, right (A) = Xbox B, left (Y) = X, top (X) = Y; ZL/ZR as full triggers; Home = Guide; Capture = Back
- [ ] Battery level shown; charging shown on the cable
- [ ] Player LEDs show the controller number; "Identify" blinks them
- [ ] Rumble in a game is felt, keeps going during long effects, and stops when it should
- [ ] "Switch off" turns the Pro Controller off over Bluetooth

## macOS

- [ ] The `.dmg` opens; the app starts after allowing it in Privacy & Security.
- [ ] macOS asks for Input Monitoring; after allowing, controllers appear.
- [ ] Lighting and battery work over USB and Bluetooth.
