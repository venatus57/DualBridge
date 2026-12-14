// Takes the README screenshots and banners from the browser demo of the app, in
// English and French, into out/. See README.md in this folder.
//
//   node shots.js          both languages
//   node shots.js fr       one language
const { chromium, devices } = require("playwright");
const fs = require("node:fs");
const path = require("node:path");

const DEMO = process.env.DEMO_URL || "http://localhost:4173/";
const OUT = path.join(__dirname, "out");
const PHONE_PAGE = path.join(__dirname, "../../app/src-tauri/src/phone.html");

const TEXT = {
  en: {
    locale: "en-US",
    skip: /^Skip$/,
    history: "Input history",
    counter: "Press counter",
    sharp: /Sharp directions/,
    draw: /Draw teams/,
    win: /^Win$/,
    phones: /Let phones join/,
    phoneName: "Leo",
    kicker: "PS4 · PS5 · Switch Pro → PC",
    tagline: "Your PlayStation and Switch Pro controllers, in every PC game.",
    chips: ["Up to 8 controllers", "Lightbar colors", "Party mode", "Vibrations that learn"],
  },
  fr: {
    locale: "fr-FR",
    skip: /^Passer$/,
    history: "Historique des touches",
    counter: "Compteur d'appuis",
    sharp: /Directions nettes/,
    draw: /Tirer les équipes/,
    win: /^Victoire$/,
    phones: /Accepter les téléphones/,
    phoneName: "Léa",
    kicker: "PS4 · PS5 · Switch Pro → PC",
    tagline: "Vos manettes PlayStation et Switch Pro, dans tous les jeux PC.",
    chips: ["Jusqu'à 8 manettes", "Couleur par manette", "Mode soirée", "Vibrations qui apprennent"],
  },
};

// The "demo" badge only exists in the browser demo: the real app looks the same without it.
const CLEAN = ".chip.warn { display: none !important; }";

// The banner is drawn over the Controllers page, with the app's own fonts, colors,
// controllers and player bar.
const BANNER_CSS = `
  #banner {
    position: fixed; inset: 0; z-index: 99999; overflow: hidden;
    background:
      radial-gradient(circle at 1px 1px, rgba(242, 239, 230, 0.07) 1px, transparent 1.6px) 0 0 / 22px 22px,
      radial-gradient(ellipse 46% 62% at 76% 44%, rgba(217, 255, 61, 0.09), transparent 70%),
      linear-gradient(180deg, #0c0c10, #09090b);
    color: var(--text);
    font-family: var(--font-body);
  }
  #banner .band { position: absolute; top: -60px; height: 760px; background: var(--volt); transform: skewX(-21deg); }
  #banner .band.a { left: 905px; width: 132px; box-shadow: 0 0 80px -10px rgba(217, 255, 61, 0.55); }
  #banner .band.b { left: 1062px; width: 30px; opacity: 0.55; }
  #banner .copy { position: absolute; left: 64px; top: 96px; width: 600px; }
  #banner .kicker {
    display: inline-flex; align-items: center; gap: 10px;
    font-family: var(--font-mono); font-stretch: 85%; font-size: 14px; font-weight: 500;
    letter-spacing: 0.16em; text-transform: uppercase; color: var(--volt);
  }
  #banner .kicker::before { content: ""; width: 26px; height: 3px; background: var(--volt); }
  #banner .logo { display: flex; align-items: center; gap: 16px; margin: 22px 0 26px -2px; }
  #banner .logo svg { width: 78px; height: 52px; flex: none; }
  #banner .logo .a { fill: var(--volt); }
  #banner .logo .b { fill: var(--paper); }
  #banner .word {
    font-family: var(--font-display); font-style: italic; font-weight: 900; font-stretch: 62%;
    font-size: 104px; line-height: 0.82; letter-spacing: 0.005em; text-transform: uppercase;
    color: var(--paper);
  }
  #banner .word b { color: var(--volt); font-weight: 900; }
  #banner .tagline { font-size: 29px; line-height: 1.22; font-weight: 650; font-stretch: 90%; color: var(--paper); max-width: 540px; }
  #banner .chips { display: flex; flex-wrap: wrap; gap: 10px 12px; margin-top: 28px; max-width: 560px; }
  #banner .chips span {
    position: relative; isolation: isolate; padding: 8px 17px 8px 19px;
    font-size: 14.5px; font-weight: 700; font-stretch: 88%; color: var(--paper);
  }
  #banner .chips span::before {
    content: ""; position: absolute; inset: 0; z-index: -1; transform: skewX(var(--skew));
    background: var(--ink-3); border-left: 3px solid var(--volt);
  }
  #banner .pad { position: absolute; filter: drop-shadow(0 26px 34px rgba(0, 0, 0, 0.7)); }
  #banner .pad .mirror { width: 100% !important; }
  #banner .pad .frame, #banner .pad .fill, #banner .pad .tl, #banner .pad .finger { display: none; }
  #banner .halo { position: absolute; border-radius: 50%; filter: blur(50px); opacity: 0.62; }
  #banner .plate {
    position: absolute; z-index: 3; isolation: isolate; padding: 2px 16px 0 13px;
    font-family: var(--font-display); font-style: italic; font-weight: 900; font-stretch: 62%;
    font-size: 46px; line-height: 1; color: #fff;
  }
  #banner .plate::before {
    content: ""; position: absolute; inset: 0; z-index: -1; transform: skewX(var(--skew));
    background: var(--c); box-shadow: 0 0 26px -4px var(--c);
  }
  #banner > .lobby { position: absolute; left: 0; right: 0; bottom: 0; }
`;

/** Builds the banner from the controllers on screen (P1 DualSense, P2 DualShock 4, P3 Pro). */
function drawBanner(T) {
  const el = (tag, cls, html) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (html !== undefined) e.innerHTML = html;
    return e;
  };
  const banner = el("div");
  banner.id = "banner";
  banner.append(el("div", "band a"), el("div", "band b"));
  const copy = el("div", "copy");
  copy.append(
    el("div", "kicker", T.kicker),
    el(
      "div",
      "logo",
      '<svg viewBox="0 0 36 24"><path class="a" d="M10 1h10L10 23H0z"/><path class="b" d="M26 1h10L26 23H16z"/></svg>' +
        '<span class="word">Dual<b>Bridge</b></span>',
    ),
    el("div", "tagline", T.tagline),
  );
  const chips = el("div", "chips");
  for (const c of T.chips) chips.append(el("span", "", c));
  copy.append(chips);
  banner.append(copy);

  const mirrors = [...document.querySelectorAll(".mirror")];
  // [controller on the page, left, top, width, turn, plate, color, plate left, plate top]
  const place = [
    [1, 672, 44, 360, -9, "P2", "#ff1a1a", 690, 76],
    [2, 918, 22, 350, 8, "P3", "#16e04a", 1196, 50],
    [0, 774, 196, 450, -2, "P1", "#0a46ff", 768, 244],
  ];
  // Glows first, then the controllers, then the plates, so no glow tints another controller.
  for (const [, left, top, width, , , color] of place) {
    const halo = el("div", "halo");
    Object.assign(halo.style, {
      left: `${left + width * 0.14}px`,
      top: `${top + width * 0.2}px`,
      width: `${width * 0.72}px`,
      height: `${width * 0.48}px`,
      background: color,
    });
    banner.append(halo);
  }
  for (const [i, left, top, width, turn] of place) {
    const pad = el("div", "pad");
    Object.assign(pad.style, { left: `${left}px`, top: `${top}px`, width: `${width}px`, transform: `rotate(${turn}deg)` });
    const mirror = mirrors[i].cloneNode(true);
    mirror.querySelectorAll(".on").forEach((n) => n.classList.remove("on"));
    pad.append(mirror);
    banner.append(pad);
  }
  for (const [, , , , , label, color, left, top] of place) {
    const plate = el("div", "plate", label);
    plate.style.setProperty("--c", color);
    Object.assign(plate.style, { left: `${left}px`, top: `${top}px` });
    banner.append(plate);
  }
  const lobby = document.querySelector("footer.lobby");
  if (lobby) banner.append(lobby.cloneNode(true));
  document.body.append(banner);
}

async function appShots(browser, lang, errors) {
  const T = TEXT[lang];
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, locale: T.locale });
  const page = await ctx.newPage();
  page.on("console", (m) => m.type() === "error" && errors.push(`${lang}: ${m.text()}`));
  page.on("pageerror", (e) => errors.push(`${lang}: ${e.message}`));
  const shot = (name) => page.screenshot({ path: path.join(OUT, `${name}-${lang}.png`) });
  const wait = (ms) => page.waitForTimeout(ms);
  const go = async (tab) => {
    await page.locator(`.tab[data-page="${tab}"]`).click();
    await wait(1100);
  };
  const scroll = async (y) => {
    await page.evaluate((y) => document.querySelector("main")?.scrollTo(0, y), y);
    await wait(400);
  };

  await page.goto(DEMO);
  await page.addStyleTag({ content: CLEAN });
  await wait(900);
  await shot("welcome");
  await page.getByRole("button", { name: T.skip }).click();
  await wait(1600);
  await shot("controllers");

  // The banner, over the same page.
  await page.setViewportSize({ width: 1280, height: 640 });
  await page.addStyleTag({ content: BANNER_CSS });
  await page.evaluate(drawBanner, T);
  await wait(700);
  await shot("banner");
  await page.evaluate(() => document.getElementById("banner")?.remove());
  await page.setViewportSize({ width: 1280, height: 800 });
  await wait(400);

  // One card shows its input history, the next one its press counter.
  await page.getByRole("button", { name: T.history }).first().click();
  await page.getByRole("button", { name: T.counter }).nth(1).click();
  await wait(6500);
  await scroll(210);
  await shot("history");
  await page.getByRole("button", { name: T.history }).first().click();
  await page.getByRole("button", { name: T.counter }).nth(1).click();
  await scroll(0);

  // Before party mode, so each controller still has its own color.
  await go("lighting");
  await shot("lighting");

  await go("profiles");
  await page.getByRole("radio", { name: /^Sticks$/ }).click();
  await wait(500);
  await page.getByText(T.sharp).first().click();
  await wait(800);
  await shot("sticks");
  await page.getByRole("radio", { name: /^Vibrations?$/ }).click();
  await wait(1000);
  await scroll(250);
  await shot("vibration");

  await go("party");
  await page.getByRole("button", { name: T.draw }).click();
  await wait(3300);
  await page.getByRole("button", { name: T.win }).first().click();
  await wait(450);
  await shot("party");
  await page.getByRole("button", { name: T.phones }).click();
  await wait(3400);
  await page.locator(".card.phones").scrollIntoViewIfNeeded();
  await wait(400);
  await shot("phones");

  await go("settings");
  await shot("settings");
  await ctx.close();
}

/** The page a phone opens, as a phone held sideways shows it, served by a stand-in PC. */
async function phoneShot(browser, lang, errors) {
  const T = TEXT[lang];
  const html = fs.readFileSync(PHONE_PAGE, "utf8");
  const ctx = await browser.newContext({ ...devices["Pixel 7 landscape"], locale: T.locale });
  const page = await ctx.newPage();
  page.on("pageerror", (e) => errors.push(`${lang} phone: ${e.message}`));
  await page.route("http://192.168.1.20:47820/**", (r) => r.fulfill({ contentType: "text/html; charset=utf-8", body: html }));
  await page.routeWebSocket(/\/ws\?/, (ws) => {
    ws.send(JSON.stringify({ t: "hello", number: 4, color: "#FFD200", team: null, teamColor: null, teamNumber: null, virtual: true }));
  });
  await page.goto("http://192.168.1.20:47820/?k=demo7k2m9q");
  await page.waitForTimeout(400);
  await page.fill("#name", T.phoneName);
  await page.click("#go");
  await page.waitForTimeout(900);
  await page.screenshot({ path: path.join(OUT, `phone-${lang}.png`) });
  await ctx.close();
}

(async () => {
  const langs = process.argv.slice(2).length ? process.argv.slice(2) : Object.keys(TEXT);
  fs.mkdirSync(OUT, { recursive: true });
  const browser = await chromium.launch();
  const errors = [];
  try {
    for (const lang of langs) {
      if (!TEXT[lang]) throw new Error(`unknown language: ${lang}`);
      await appShots(browser, lang, errors);
      await phoneShot(browser, lang, errors);
      console.log(`${lang}: done`);
    }
  } finally {
    await browser.close();
  }
  if (errors.length) {
    console.error(errors.join("\n"));
    process.exitCode = 1;
  }
})();
