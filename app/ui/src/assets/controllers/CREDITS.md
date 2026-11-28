# Controller photos

The pictures of the controllers in the app are real photos from
[Wikimedia Commons](https://commons.wikimedia.org). They are not covered by
the project's GPL-3.0 license: each one keeps the license below.

| Files | Original photo | Author | License |
| --- | --- | --- | --- |
| `dualsense*.webp` | [Playstation 5 DualSense controller in Midnight Black, 2026-02-07 (front).jpg](https://commons.wikimedia.org/wiki/File:Playstation_5_DualSense_controller_in_Midnight_Black,_2026-02-07_(front).jpg) | Chris Woodrich | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) |
| `dualshock4*.webp` | [DualShock 4.jpg](https://commons.wikimedia.org/wiki/File:DualShock_4.jpg) | Evan-Amos | Public domain |
| `pro*.webp` | [Nintendo-Switch-Pro-Controller-FL.jpg](https://commons.wikimedia.org/wiki/File:Nintendo-Switch-Pro-Controller-FL.jpg) | Evan-Amos | Public domain |

## What was changed

All three photos were cut out of their background, resized, and given a soft
shadow. The stick caps were separated into their own files
(`*-stick-l.webp`, `*-stick-r.webp`) so the app can move them, leaving a dark
well in the main picture.

- **DualSense**: the light bar, lit in blue in the photo, was turned off.
  Its glow is kept as a mask (`dualsense-light.webp`, with the bright core in
  `dualsense-core.webp`) that the app colors with the real light bar color.
  These modified pictures are shared under the same license, CC BY-SA 4.0.
- **DualShock 4** and **Pro Controller**: the photos, taken at an angle, were
  turned to sit level (22° and 13°).

The scripts that made these files are in `tools/controller-art/`.

PlayStation, DualSense and DualShock are trademarks of Sony Interactive
Entertainment; Nintendo Switch is a trademark of Nintendo. DualBridge is not
affiliated with either.
