#!/usr/bin/env python3
"""Render catalog shots through Phaseglass and encode a silent web loop."""
import argparse
import hashlib
import json
import shutil
import math
import os
from pathlib import Path
import subprocess as sp
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def render(config, output, sheet):
    width, fps = config["width"], config["fps"]
    seconds = config.get("secondsPerShot", 1)
    if not isinstance(fps, int) or not 1 <= fps <= 60:
        raise SystemExit("fps must be an integer from 1 to 60.")
    if not isinstance(seconds, (int, float)) or not 0 < seconds <= 60:
        raise SystemExit("secondsPerShot must be positive and at most 60.")
    frames_per_shot = 1 if sheet else round(fps * seconds)
    if frames_per_shot < 1:
        raise SystemExit("Each shot must last at least one frame.")
    size = f"{width}x{width // 2}"
    count = len(config["shots"])
    command = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y",
               "-f", "rawvideo", "-pix_fmt", "bgra", "-s", size, "-r", str(fps), "-i", "pipe:0"]
    if sheet:
        columns = min(count, 4)
        rows = math.ceil(count / columns)
        command += ["-vf", f"scale=400:200,tile={columns}x{rows}:padding=3", "-frames:v", "1", "-q:v", "2"]
    else:
        command += ["-an", "-vf", "scale=out_color_matrix=bt709:out_range=tv",
                    "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709",
                    "-pix_fmt", "yuv420p", "-c:v", "libx264", "-crf", str(config.get("crf", 21)),
                    "-preset", "slow",
                    "-g", str(frames_per_shot), "-keyint_min", str(frames_per_shot), "-sc_threshold", "0", "-movflags", "+faststart"]

    # No screen capture or intermediate frame files. Pipe backpressure limits memory.
    native = Path(os.environ.get("CARGO_TARGET_DIR", "target")) / "debug/phaseglass"
    with sp.Popen([native, "--hero-frames"], stdin=sp.PIPE, stdout=sp.PIPE) as process:
        process.stdin.write(json.dumps(dict(config, framesPerShot=frames_per_shot)).encode())
        process.stdin.close()
        try:
            sp.run([*command, output], stdin=process.stdout, check=True)
        finally:
            process.stdout.close()
        if process.wait():
            raise SystemExit("Phaseglass frame export failed.")
    if not sheet:
        frames = sp.check_output(["ffprobe", "-v", "error", "-select_streams", "v:0",
                                  "-show_entries", "stream=nb_frames", "-of", "csv=p=0", output])
        if int(frames) != count * frames_per_shot:
            raise SystemExit("Incomplete hero reel.")


def publish_media(movie):
    """Keep the Pages deployment independent of Metal and FFmpeg on CI."""
    media = Path("site/media")
    media.mkdir(exist_ok=True)
    poster = media / "hero.jpg"
    sp.run(["ffmpeg", "-v", "error", "-y", "-i", movie, "-frames:v", "1",
            "-vf", "scale=1440:-1", "-q:v", "2", poster], check=True)
    clip = media / "hero.mp4"
    shutil.copyfile(movie, clip)
    with (media / "SHA256SUMS").open("w") as out:
        for path in (Path("site/hero.json"), poster, clip):
            print(hashlib.sha256(path.read_bytes()).hexdigest(), path, sep="  ", file=out)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("config", nargs="?", type=Path, default=ROOT / "site/hero.json")
    parser.add_argument("--sheet", action="store_true", help="Preview one still per shot")
    parser.add_argument("--movie-only", action="store_true", help="Skip the HTML build")
    parser.add_argument("--publish", action="store_true", help="Refresh the checked-in Pages media")
    args = parser.parse_args()
    if args.publish and (args.sheet or args.config.resolve() != ROOT / "site/hero.json"):
        parser.error("--publish requires the default reel and cannot be used with --sheet")
    source = args.config.resolve()
    os.chdir(ROOT)
    recipe = source.read_bytes()
    config = json.loads(recipe)
    if not config["shots"]:
        parser.error("Choose at least one shot")
    sp.run(["cargo", "build", "--locked"], check=True)
    Path("target").mkdir(exist_ok=True)
    destination = Path("site/hero.mp4")
    if args.sheet:
        config.update(width=960)
        destination = Path("target/hero-sheet.jpg")
    with tempfile.TemporaryDirectory(dir=destination.parent) as temp:
        result = Path(temp) / destination.name
        render(config, result, args.sheet)
        result.replace(destination)
    print(f"Built {destination}", flush=True)
    if args.sheet:
        return
    Path("target/hero-config.json").write_bytes(recipe)
    if args.publish:
        publish_media(destination)
    if not args.movie_only:
        sp.run(["cargo", "run", "--locked", "--example", "homepage", "--", "--reel", source], check=True)


if __name__ == "__main__":
    main()
