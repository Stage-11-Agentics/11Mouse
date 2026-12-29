# The 11mouse website

The page at [11mouse.com](https://11mouse.com). One static page, no framework, no build step,
no trackers and no requests to any other host. Its words come from the fork's
[README](/.github/README.md); keep the two in step.

## Layout

| Path | What |
|---|---|
| `public/` | Everything that is served. `index.html` holds the page and its styles. |
| `public/theme.js`, `public/site.js` | The theme (system by default, with a Light / Dark switch) and the film. |
| `public/rose.js` | The rose to try, under the film: a demo with pretend tabs. It keeps the app's own numbers and rules from `crates/openlogi-overlay/src/rose.rs`; if those change, change them here. |
| `public/film/` | The right-then-left film: a wide cut and a near-square cut for phones, each in light and dark, with a first-frame poster and a still. |
| `public/img/` | The pictures from [`fork/screenshots`](/fork/screenshots), as WebP. |
| `public/fonts/` | JetBrains Mono, Latin subset, with its license (`OFL.txt`). Prose uses the system font. |
| `public/_headers` | Response headers: a content security policy that allows this origin only, cache times, and `no-transform`, which stops the host adding its analytics script to the page. |
| `wrangler.jsonc`, `worker.js` | The site: a Cloudflare Worker serving static assets on `11mouse.com`. Its one script runs only for `/film/*`, to answer byte-range requests, which Safari on older iPhones needs before it will play a video. |
| `redirect/` | A second, tiny Worker: `www.11mouse.com`, `elevenmouse.com` and `www.elevenmouse.com` redirect to `https://11mouse.com`. |
| `tools/feather.py` | Softens where a ring picture's shadow was cropped, before it becomes a WebP. |
| `tools/og.py` | Draws the share image (`public/og.png`) and the touch icon. |

## Look at it

```sh
cd fork/site/public && python3 -m http.server 8011 --bind 127.0.0.1
```

Then open `http://127.0.0.1:8011/`. The page also works opened straight from the file.
Check both themes and a phone width before publishing: the hero swaps to the phone cut of
the film at 640 px and under.

## Publish

Both Workers deploy with Wrangler, given a Cloudflare API token and account id in the
environment (`CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`). The first deploy of each also
creates the DNS records and certificates for its names.

```sh
cd fork/site          && npx wrangler@4 deploy
cd fork/site/redirect && npx wrangler@4 deploy
```

## Updating the pictures

```sh
python3 fork/site/tools/feather.py fork/screenshots/rose-light.png /tmp/rose-light.png
cwebp -lossless -z 9 -exact /tmp/rose-light.png -o fork/site/public/img/rose-light.webp
```

The film's frames are composed from the overlay's own offscreen renders
([`fork/preview/render.sh`](/fork/preview/render.sh)), on the page's sheet colours
(`#FFFFFF` and `#111214`), so the film sits flush on the page in both themes.

The font is `pyftsubset "JetBrainsMono[wght].ttf" --flavor=woff2` over Basic Latin, Latin-1,
the arrows and the two status squares.

## The download

The download buttons (the hero and the Install zone) link to the newest release's disk image,
`releases/latest/download/11mouse-macos-universal.dmg`, so a new version needs no change here.
The page names no version on purpose. If the oldest macOS, the chips, or what the first run
asks for changes, update the hero's line and the Install zone together;
[`fork/INSTALL.md`](/fork/INSTALL.md) is the source for those words.

## The mark

A mouse from above with its right button held, the first beat of right-then-left. Orange is
a button held down. It is 11mouse's own; OpenLogi's name, logo and icon belong to AprilNEA
([`design/LICENSE`](/design/LICENSE)) and do not appear on the site.
