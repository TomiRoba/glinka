<p align="center"><img src="docs/icon.webp" width="120" alt=""></p>
<h1 align="center">Glinka · Глинка</h1>
<p align="center">A quiet game about clay, for Android and Windows. Free, open source, no ads, works offline.</p>
<p align="center"><img src="docs/screens.webp" alt="Main screen, an order, the potter's wheel, baking, painting and the auction"></p>

You are a sculptor. Your wheel stands in the middle of a spruce forest, or in a workshop with whitewashed walls if you prefer. Customers come with little stories and a vase in mind. Spin the clay, give it its form, bake it, and then colour it, layer by layer, with patterns and tattoos. Buy new ones with what you earn. No orders? Make whatever you like and take it to the auction hall, where other people come in and bid every time.

* Any shape: 16 ready forms or your own profile, up to 12 sides, twist, dents by hand, 16 carvings, handles, feet and rims
* 28 colours in every tone, for the whole vase or only a part of it, 18 patterns, 24 tattoos, 7 glazes, and a brush
* Huge trees which sway in the wind, light between them, birds, butterflies, fireflies, and a cat who drops in now and then
* Seasons and weather: rain, snow, falling leaves and fireflies, with their own sounds and orders
* Red, white, black and sparkling clay, each with its own look after the kiln
* A vase which cracks in the kiln is mended with gold and is worth more than before
* The cat may leave a print of its paw in the wet clay
* A vase of the day, the same for everybody, and a shelf for the ones you would rather keep
* Small slips are forgiven, and customers never ask for something you do not own
* A light theme by day and a dark one by night, with an icon for each
* 10 languages: English, Русский, Українська, 한국어, 日本語, 中文, Deutsch, Français, Español, Português
* Ambient music and all sounds are synthesised while you play
* Updates itself from the releases of this repository, checked by SHA-256

**[Download](https://github.com/TomiRoba/glinka/releases/latest)**

## По-русски

Ты скульптор, и твой гончарный круг стоит в самой чаще елового леса. Любишь стены — в настройках есть мастерская. Заказчики приносят истории и просят вазы: раскрути глину, дай ей форму, испеки, а потом раскрась по слоям, добавь узоры и татуировки. На заработанное покупай новые. Нет заказов — лепи что хочется и неси в зал аукциона: каждый раз туда приходят и торгуются другие люди. Любимые вазы можно не продавать, а расставить вокруг круга. Треснувшую в печи — залить золотом. За окном меняются времена года, кот иногда оставляет след на сырой глине, а раз в день у всех игроков одна и та же ваза.

## How it is made

Rust and OpenGL ES 2.0, without an engine. The whole Android package is about 8 MB.

| | |
|---|---|
| `core` | the game: clay, painting, orders, interface, sound, drawing |
| `desktop` | window, sound output, saving and updates on computers |
| `android` | a thin Java shell and the JNI bindings |
| `tools/bake` | paints the forest and computes the light of both places and of the auction hall, by day and by night |

The light is baked, so it costs next to nothing on a phone; on slow ones the game turns reflections off and lowers the resolution by itself.

```sh
cargo run --release -p glinka          # play on a computer
cargo test -p glinka-core
python tools/build_apk.py              # Android package with a debug key; needs a JDK, SDK 36 and an NDK
```

`desktop/src/main.rs` lists the options for screenshots. After a change of the places run `cargo run --release -p bake` and `python tools/pack_light.py`.

Releases are signed on the computer which has the key: `python tools/build_apk.py --release --describe build/glinka-windows.exe`, then `gh release create`. [release.yml](.github/workflows/release.yml) does the same on GitHub when the key is stored there.

## Licence

The code is [MIT](LICENSE). The fonts (Nunito, Jua, M PLUS Rounded 1c, Noto Sans SC, reduced to the needed letters) are under the SIL Open Font License, see `core/assets/fonts`.
