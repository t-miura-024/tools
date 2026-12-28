#!/usr/bin/env python3
"""Fetch a YouTube video's description, subtitles and comments as one Markdown file.

Uses yt-dlp (installed via the tools repo: manifests/Brewfile -> mt tool install).
The video itself is never downloaded (--skip-download).

Usage:
    yt-fetch.py <URL or VIDEO_ID> [--out DIR] [--max-comments 100]
                  [--no-comments] [--cookies-from-browser chrome]

Output (in --out, default ./yt-fetch-<video_id>/):
    content.md   - ## Description / ## Transcript / ## Comments sections
    info.json    - raw yt-dlp info (kept for re-extraction without re-fetching)

Notes:
    Subtitle language is chosen from info.json, not with a broad --sub-langs
    pattern: a pattern like "ja.*" also matches auto-translation tracks
    ("ja-en" = Japanese translated from English), whose download endpoint
    is rate-limited (HTTP 429). Manual subtitles win over auto captions,
    Japanese wins over English. A subtitle download failure degrades to
    "(no subtitles available)" instead of failing the whole fetch, so the
    description and comments are never lost over a caption error.
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path


def fail(msg: str) -> "SystemExit":
    print(f"error: {msg}", file=sys.stderr)
    return SystemExit(1)


def run(cmd: list[str]) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, capture_output=True, text=True)


def clean_vtt(text: str) -> str:
    """Turn a WebVTT caption file into plain transcript text.

    Drops the header, cue identifiers, timestamps and inline tags, and
    collapses the rolling duplication of auto-generated captions by
    removing consecutive duplicate lines.
    """
    lines: list[str] = []
    for raw in text.splitlines():
        line = raw.strip()
        if not line:
            continue
        if line.startswith(("WEBVTT", "Kind:", "Language:", "NOTE")):
            continue
        if "-->" in line:  # cue timing line
            continue
        if re.fullmatch(r"\d+", line):  # cue identifier
            continue
        line = re.sub(r"<[^>]+>", "", line)  # inline tags like <c>...</c>
        line = line.strip()
        if line and (not lines or lines[-1] != line):
            lines.append(line)
    return "\n".join(lines)


def is_translation_track(lang: str) -> bool:
    """Auto-translation tracks look like 'ja-en' (target-source, lowercase).

    Genuine variants use uppercase region/script suffixes ('en-US',
    'zh-Hans'), so a trailing lowercase 2-letter suffix marks a translation.
    """
    return re.search(r"-[a-z]{2}$", lang) is not None


def choose_language(info: dict) -> tuple[str, bool] | None:
    """Return (language, is_manual) preferring manual > auto, ja > en."""
    def rank(lang: str) -> tuple[int, str]:
        if lang.startswith("ja"):
            return (0, lang)
        if lang.startswith("en"):
            return (1, lang)
        return (2, lang)

    for source, is_manual in ((info.get("subtitles"), True),
                              (info.get("automatic_captions"), False)):
        if not source:
            continue
        langs = [k for k in source if not is_translation_track(k)]
        if langs:
            return sorted(langs, key=rank)[0], is_manual
    return None


def fetch_transcript(url: str, out_dir: Path, info: dict,
                     cookies: str | None) -> str:
    choice = choose_language(info)
    if choice is None:
        return ""
    lang, is_manual = choice
    cmd = ["yt-dlp", "--skip-download", "--no-playlist",
           "--write-subs" if is_manual else "--write-auto-subs",
           "--sub-langs", re.escape(lang), "--sub-format", "vtt",
           "--sleep-subtitles", "5",
           "-o", str(out_dir / "%(id)s.%(ext)s")]
    if cookies:
        cmd += ["--cookies-from-browser", cookies]
    cmd.append(url)
    for attempt in range(2):
        result = run(cmd)
        vtts = sorted(out_dir.glob(f"*.{lang}.vtt"))
        if result.returncode == 0 and vtts:
            return clean_vtt(vtts[0].read_text(encoding="utf-8", errors="replace"))
        if attempt == 0:
            print("subtitle download failed once, retrying in 10s ...",
                  file=sys.stderr)
            time.sleep(10)
    print(f"warning: subtitle download failed for language '{lang}':\n"
          f"{result.stderr.strip()}", file=sys.stderr)
    return ""


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("url", help="YouTube URL or video ID")
    parser.add_argument("--out", help="output directory (default: ./yt-fetch-<video_id>/)")
    parser.add_argument("--max-comments", type=int, default=100,
                        help="max top-level comments to keep (default: 100, 0 = all)")
    parser.add_argument("--no-comments", action="store_true", help="skip comment extraction")
    parser.add_argument("--cookies-from-browser", metavar="BROWSER",
                        help="pass through to yt-dlp (e.g. chrome) when a video needs login")
    args = parser.parse_args()

    if shutil.which("yt-dlp") is None:
        raise fail("yt-dlp not found. Install it via the tools repo: "
                   'add brew "yt-dlp" to manifests/Brewfile and run `mt tool install`.')

    url = args.url
    if re.fullmatch(r"[A-Za-z0-9_-]{11}", url):
        url = f"https://www.youtube.com/watch?v={url}"

    probe = run(["yt-dlp", "--skip-download", "--no-playlist",
                 "--print", "%(id)s", url])
    if probe.returncode != 0:
        raise fail(f"yt-dlp could not resolve the video:\n{probe.stderr.strip()}")
    video_id = probe.stdout.strip().splitlines()[-1]

    out_dir = Path(args.out) if args.out else Path(f"yt-fetch-{video_id}")
    out_dir.mkdir(parents=True, exist_ok=True)

    # Step 1: info.json (description + comments). No subtitles yet.
    cmd = ["yt-dlp", "--skip-download", "--no-playlist", "--write-info-json",
           "-o", str(out_dir / "%(id)s.%(ext)s")]
    if not args.no_comments:
        cmd += ["--write-comments"]
        if args.max_comments > 0:
            cmd += ["--extractor-args",
                    f"youtube:max_comments={args.max_comments},all,all,10"]
    if args.cookies_from_browser:
        cmd += ["--cookies-from-browser", args.cookies_from_browser]
    cmd.append(url)

    print(f"fetching {url} ...", file=sys.stderr)
    result = run(cmd)
    if result.returncode != 0:
        raise fail(f"yt-dlp failed:\n{result.stderr.strip()}")

    info_path = out_dir / f"{video_id}.info.json"
    if not info_path.exists():
        raise fail(f"info.json was not written (expected {info_path})")
    info = json.loads(info_path.read_text(encoding="utf-8"))
    shutil.copyfile(info_path, out_dir / "info.json")
    info_path.unlink()

    # Step 2: subtitles for the single chosen language.
    transcript = fetch_transcript(url, out_dir, info, args.cookies_from_browser)
    for vtt in out_dir.glob("*.vtt"):
        vtt.unlink()

    description = (info.get("description") or "").strip()
    comments = info.get("comments") or []

    parts = [f"# {info.get('title') or video_id}", "", f"Source: {url}", ""]
    parts += ["## Description", "", description or "(no description)", ""]
    parts += ["## Transcript", "", transcript or "(no subtitles available)", ""]
    if not args.no_comments:
        parts += [f"## Comments ({len(comments)})", ""]
        for c in comments:
            author = c.get("author") or "unknown"
            like = c.get("like_count")
            head = f"- **{author}**" + (f" (likes: {like})" if like else "")
            body = (c.get("text") or "").strip().replace("\n", "\n  ")
            parts.append(f"{head}: {body}")
        parts.append("")

    md_path = out_dir / "content.md"
    md_path.write_text("\n".join(parts), encoding="utf-8")
    print(f"done: {md_path} "
          f"(description: {len(description)} chars, "
          f"transcript: {len(transcript)} chars, comments: {len(comments)})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
