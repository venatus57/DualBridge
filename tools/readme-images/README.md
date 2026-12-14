# README images

The screenshots and banners in `docs/images/` come from the browser demo of the
app (`npm run dev` or a preview build, with simulated controllers):

- `shots.js` drives the demo with Playwright and saves full-size PNGs in `out/`:
  every page in English and French, the banner (drawn over the Controllers page
  with the app's own fonts, colors and controller pictures), and the phone page
  as a phone held sideways shows it.
- `convert.py` turns them into the WebP files the README uses, puts the phone
  page in a phone frame, and makes `social-preview.png` from the English banner.

## Requirements

Node.js 22 and Python 3 with Pillow:

```sh
npm install
npx playwright install chromium
python -m pip install pillow
```

## Updating the images

In one terminal, build the interface and serve it:

```sh
cd app
npm run build
npx vite preview --port 4173 --strictPort
```

In another one:

```sh
cd tools/readme-images
node shots.js        # or: node shots.js fr
python convert.py
```

Look at the results before committing them: the demo picks the teams at random
and the controllers move on their own, so each run is a little different.

`social-preview.png` is not used by the README: it is the picture GitHub shows
when the repository is shared. Upload it in the repository's
**Settings > General > Social preview**.

The images show the controller photos from `app/ui/src/assets/controllers/`,
so they keep the license of the DualSense photo, CC BY-SA 4.0 (see `CREDITS.md`
there).
