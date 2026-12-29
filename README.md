<div align="center">

<img src="docs/logo.png" alt="Glinka · Глинка" width="128" />

# Glinka · Глинка

**A quiet game about clay, for Android and Windows.**<br>
Spin it, shape it, bake it, paint it,<br>
then hand it to a customer or take it to auction.

<a href="https://github.com/TomiRoba/glinka/releases/latest"><img alt="Get Glinka for Android" height="56" src="docs/buttons/android.svg"></a>
<a href="https://github.com/TomiRoba/glinka/releases/latest/download/glinka-windows.exe"><img alt="Download Glinka for Windows" height="56" src="docs/buttons/windows.svg"></a>
<a href="https://t.me/TomiRoba"><img alt="Write on Telegram" height="56" src="docs/buttons/telegram.svg"></a>

[![release](https://img.shields.io/github/v/release/TomiRoba/glinka?style=flat&labelColor=1c1c1f&color=e8a06a&label=release&logo=github&logoColor=e8a06a)](https://github.com/TomiRoba/glinka/releases/latest)
[![downloads](https://img.shields.io/github/downloads/TomiRoba/glinka/total?style=flat&labelColor=1c1c1f&color=e8a06a&label=downloads&logo=icloud&logoColor=e8a06a)](https://github.com/TomiRoba/glinka/releases)
[![platform](https://img.shields.io/badge/platform-Android%20|%20Windows-e8a06a?style=flat&labelColor=1c1c1f)](https://github.com/TomiRoba/glinka/releases/latest)
[![Rust](https://img.shields.io/badge/language-Rust-e8a06a?style=flat&labelColor=1c1c1f&logo=rust&logoColor=e8a06a)](https://github.com/TomiRoba/glinka)
[![license](https://img.shields.io/github/license/TomiRoba/glinka?style=flat&labelColor=1c1c1f&color=e8a06a&label=license)](LICENSE)

---

![The wheel in the forest, shaping, painting, a finished order and the auction hall](docs/cards.webp)

</div>

You are a sculptor. Your wheel stands in the middle of a spruce forest, or in a workshop with whitewashed walls if you prefer. Customers come with little stories and a vase in mind. Spin the clay, give it its form, bake it, and then colour it, layer by layer, with patterns and tattoos. Buy new ones with what you earn. No orders? Make whatever you like and take it to the auction hall, where other people come in and bid every time.

## ✨ Features

- 🏺 **Any shape**: 16 ready forms or your own profile, twist, dents by hand, carving and handles.
- 🎨 **28 colours**, 18 patterns, 24 tattoos, 7 glazes and a brush.
- 🌲 **A living forest**: huge trees in the wind, birds, butterflies, fireflies and a cat.
- 🍂 **Seasons and weather**, with their own sounds and orders.
- 🔥 **A kiln** that sometimes cracks a vase. Mended with gold, it is worth more than before.
- 🔨 **An auction hall** where other people bid every time.
- 📅 A vase of the day, the same for everybody.
- 🌗 A light theme by day and a dark one by night, with an icon for each.
- 🎵 Music and sounds made while you play.
- 🌍 10 languages.
- ✋ No ads, works offline.
- 📖 Free and open source.

<details>
<summary><b>Every feature in detail</b></summary>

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

</details>

<details>
<summary><b>По-русски</b></summary>

Ты скульптор, и твой гончарный круг стоит в самой чаще елового леса. Любишь стены — в настройках есть мастерская. Заказчики приносят истории и просят вазы: раскрути глину, дай ей форму, испеки, а потом раскрась по слоям, добавь узоры и татуировки. На заработанное покупай новые. Нет заказов — лепи что хочется и неси в зал аукциона: каждый раз туда приходят и торгуются другие люди. Любимые вазы можно не продавать, а расставить вокруг круга. Треснувшую в печи — залить золотом. За окном меняются времена года, кот иногда оставляет след на сырой глине, а раз в день у всех игроков одна и та же ваза.

</details>

## 🛠️ How it is made

Rust and OpenGL ES 2.0, without an engine. The whole Android package is about 12 MB.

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

## 📜 License

The code is [MIT](LICENSE). The fonts (Nunito, Jua, M PLUS Rounded 1c, Noto Sans SC, reduced to the needed letters) are under the SIL Open Font License, see `core/assets/fonts`.
