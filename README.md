<div align="center">

<img src="simge/io.tellal.Tellal.svg" width="112" alt="Tellal icon">

# Tellal

**Turns a song and its lyrics into a 3D lyric video.**

Drop the song, paste the lyrics, press *Make the video*. Written in Rust with GTK4 and wgpu.

English | [Türkçe](README.tr.md)

<img src="docs/sahneler.jpg" width="860" alt="Nine scenes from Tellal videos: burning words, neon letters, a word wall, a newspaper headline, a mirror floor and a scene shattering like glass">

</div>

## What it does

- **Finds the timing by itself.** It separates the voice from the music, looks for the moment each word is sung, and checks the result with a second model. This runs on your computer.
- **The whole song or just a part.** Choose the part on the waveform, or let Tellal suggest the best 15, 30 or 60 seconds. You can paste the full lyrics or just some of them: Tellal listens to the voice, uses only the lines sung there, and adds a missing word the way it hears it.
- **Two styles.** *Mixed* changes scene, color and layout all the time. *Word wall* builds one big dark wall of words in different fonts, and the camera flies from word to word.
- **3D scenes.** Words fly in huge and recede, collide, fall, circle on a ring and rush through a tunnel. Letters scatter with real physics and whole scenes shatter like glass.
- **Effects that follow the lyrics.** Words for fire throw sparks, words for bombs shake the screen, words for turning roll the camera (Turkish lyrics).
- **Objects for important words.** A police car, a phone, a plane or falling money appears next to the words. Words for police, ambulance and fire engine light the scene with a red and blue siren.
- **Speech bubbles, phones, signs and newspapers.** Some lines are written in a bubble, on a phone screen, on a swinging sign or as a newspaper headline.
- **More looks.** Neon letters, a mirror floor, video playing inside the letters, words that turn to dust, glitches on strong beats.
- **Recognizes the chorus.** The same chorus returns with the same kind of scene, a little stronger and with another image each time.
- **Instrumental parts stay alive.** Intros, breaks and outros are split into scenes: a swirl of letters, boxes that ripple with the music, nested gates, a record. The scene tightens as the lyrics approach.
- **Names in the intro.** The artist and title move in and leave after four or five seconds. There are four intros: a hit on the beat, a street wall, a trailer and a cassette. If the lyrics start right away, the names appear in the corner.
- **Three outros.** All the lyrics weave the title of the song, the video rewinds, or it closes with a final blow.
- **Your signature.** Enter your handle and initials once in Settings; they go on every video and close it as a logo.
- **Made for rap.** Rhyming syllables glow in the same color. The hardest line hits alone in the dark. With `Name:` lines in the lyrics, each voice gets its own color and side.
- **Colors from the song.** Colors come from the cover art, or else from the song's mood.
- **Videos without images.** Turn off "Add images" and the video has only the lyrics, scenes and effects; the lyrics are not sent anywhere.
- **Speed gauge (optional).** A dial in the corner shows syllables per second, the syllable count and the record.
- **Preview and shuffle.** A quick low-quality preview shows the result first; Shuffle tries other scenes and colors, and the scenes you lock stay the same.
- **Corrections.** Drag a word on the waveform to fix its timing; doubtful words are marked. Change, remove or search the image of any word.
- **Share package.** One button puts a portrait video, cover image, caption and hashtags in one folder.
- **Landscape, portrait or both, 4K or 1080p**, at 60 frames per second. Songs can wait in a queue.

### Optional keys

Both keys are entered in Settings and kept in the desktop keyring. Without them Tellal uses its own word list and built-in silhouettes.

- **[Pixabay](https://pixabay.com/api/docs/):** real cut-out photos and blurred background videos. Only the search words are sent.
- **Claude ([Anthropic API](https://platform.claude.com/)):** reads the lyrics and chooses which word gets which image and which line hits hardest. The full lyrics are sent to Anthropic, which may keep them for 30 days, and usage is billed to your account.

Videos are saved in `Tellal` inside your videos folder.

<img src="docs/ekran-en.png" width="640" alt="The Tellal window: lyrics and the waveform on the left, song, format, style and quality on the right">

## Requirements

| | |
|---|---|
| Libraries | GTK 4.14 or newer, libadwaita 1.5 or newer |
| Tools | `ffmpeg` |
| Graphics | Vulkan. Videos are encoded on NVIDIA cards, on the processor otherwise |
| Memory | About 5 GB free while the voice is separated |
| Build tools | Rust 1.95 or newer, a C compiler |

Listening models are downloaded for the first video. The alignment model is for Turkish.

If `~/.local/share/tellal/araclar/whisper-cli` and a Whisper model exist, the timing is also checked with them; otherwise that step is skipped.

## Install

Install it in one click with [Farika](https://github.com/FarukSavur/farika), or build it from source:

```bash
./kur.sh
```

Run `./kaldir.sh` to remove it. Your videos are kept.

## License

MIT. The fonts (Bebas Neue, Anton, Abril Fatface, Caveat Brush, Courier Prime, Lobster) are under the SIL Open Font License; see `yazi/`. The silhouettes come from [game-icons.net](https://game-icons.net) under CC BY 3.0; the authors are listed in [`nesne/KAYNAK.txt`](nesne/KAYNAK.txt). Photos and videos come from [Pixabay](https://pixabay.com).
