# Acknowledgements

Nosedive adapts normalization and candidate ranking from [DeskDive](https://github.com/lymvista/DeskDive/blob/def787a602419dcd3662ee1ccba5e7e2bb789040/src/models/decider/local.rs) under the MIT option. The complete permission notice follows.

MIT License

Copyright (c) 2026 DeskDive contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

The desktop app contains [whisper.cpp](https://github.com/ggml-org/whisper.cpp) with ggml, through the [whisper-rs](https://crates.io/crates/whisper-rs) crates (Unlicense). It is under the MIT license with the same text as above, Copyright (c) 2023-2024 The ggml authors. Speech models are not part of the download. They are Whisper models by OpenAI, released under the MIT license, converted by the whisper.cpp project.

The following projects informed the design. No brand assets from these projects are included.

* [Freefall](https://github.com/walidboulanouar/freefall/blob/67d3757/LICENSE) · MIT · Copyright (c) 2026 Freefall contributors
* [OpenDive](https://github.com/elreco/opendive/blob/da283ed/LICENSE) and [OpenSky](https://github.com/saadkamal/opensky/blob/4c1b65e/LICENSE) · MIT · Copyright (c) 2026 Saad Kamal and Opensky contributors

See [research](docs/research.md) for additional references. Rust dependencies are enumerated in Cargo.lock. Inspect their license expressions with `cargo deny list`.
