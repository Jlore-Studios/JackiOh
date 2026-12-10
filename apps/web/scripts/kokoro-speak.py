#!/usr/bin/env python3
"""Speaks gen-voice.mjs's Kokoro lines to WAV (SPEC §10.11; R501's third backend).

gen-voice.mjs starts this once per worker and reads its stdout: one line per job, `ok <key>` once
`<out>/<key>.wav` is written, or `fail <key> <why>`. The WAV is the model's own output, mono 32-bit
float at 24 kHz; gen-voice.mjs trims, pitches, filters, levels and encodes it.

    python3 -X utf8 kokoro-speak.py --jobs <jobs.json> --out <dir> [--threads <n>]

The jobs file is UTF-8 JSON, a list of {"key", "blend", "lang", "speed", "text"}. A blend is a list
of [pack, weight] pairs, Kokoro-82M's English voice packs (`af_heart`, `bm_george`) and their whole
weights, averaged by weight into the one voice the line is spoken in; `lang` picks the phonemizer,
"a" American English or "b" British English.

The model and the voices are Kokoro-82M (Apache-2.0) at the revision REVISION pins, fetched once into
the Hugging Face cache. The noise the vocoder draws is seeded per line, so a line renders the same
on the same machine and library versions. kokoro-requirements.txt beside this file lists the
packages, pinned.
"""

import argparse
import json
import os
import sys

REPO = "hexgrad/Kokoro-82M"
# Kokoro-82M's commit on Hugging Face; gen-voice.mjs's KOKORO_MODEL names it too, in every line's hash.
REVISION = "f3ff3571791e39611d31c381e3a41a3af07b4987"
WEIGHTS = "kokoro-v1_0.pth"
SAMPLE_RATE = 24000
SEED = 0
LANGS = ("a", "b")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--jobs", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--threads", type=int, default=0)
    args = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)

    import numpy
    import soundfile
    import torch
    from huggingface_hub import hf_hub_download
    from kokoro import KModel, KPipeline

    if args.threads > 0:
        torch.set_num_threads(args.threads)

    def fetch(name: str) -> str:
        return hf_hub_download(repo_id=REPO, filename=name, revision=REVISION)

    model = KModel(repo_id=REPO, config=fetch("config.json"), model=fetch(WEIGHTS)).to("cpu").eval()
    pipelines: dict = {}
    packs: dict = {}

    def pipeline(lang: str):
        if lang not in pipelines:
            pipelines[lang] = KPipeline(lang_code=lang, repo_id=REPO, model=model)
        return pipelines[lang]

    def blended(blend: list):
        name = ",".join(f"{pack}:{weight}" for pack, weight in blend)
        if name not in packs:
            total = sum(weight for _, weight in blend)
            loaded = [torch.load(fetch(f"voices/{pack}.pt"), weights_only=True) * (weight / total) for pack, weight in blend]
            packs[name] = torch.sum(torch.stack(loaded), dim=0)
        return packs[name]

    with open(args.jobs, encoding="utf-8") as handle:
        jobs = json.load(handle)
    for job in jobs:
        key = job["key"]
        try:
            lang = job["lang"]
            if lang not in LANGS:
                raise ValueError(f"lang {lang} is not English")
            torch.manual_seed(SEED)
            with torch.inference_mode():
                results = pipeline(lang)(job["text"], voice=blended(job["blend"]), speed=job["speed"])
                chunks = [result.audio.numpy() for result in results if result.audio is not None]
            if not chunks:
                raise RuntimeError("the model returned no audio")
            soundfile.write(os.path.join(args.out, f"{key}.wav"), numpy.concatenate(chunks), SAMPLE_RATE, subtype="FLOAT")
            print(f"ok {key}")
        except Exception as err:  # noqa: BLE001 -- one line's failure is reported and the rest still render
            print(f"fail {key} {' '.join(str(err).split())}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
