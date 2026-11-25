# The music box's look-up helper (`web.rs` `held`): the makers' yt-dlp held open, since
# starting it is most of a look-up (0.46 s of processor to start, 0.03 a song after;
# a run per song was 0.7; measured 2026-11-12). A link a line comes in, a JSON line
# goes out: `found` (the five lines `mp_youtube::PRINT` names, in its order) or `error`
# (yt-dlp's own words), and `visitor`. It leaves after `IDLE` seconds with nothing
# asked, or when its way in closes; an empty line starts those seconds again.
#
# A look-up is first the short ask: YouTube's player answer alone (60 KB, 0.15 s), its
# 1.5 MB watch page skipped, which YouTube allows only with a visitor pass (taken from
# one watch page, then kept: the strip hands it to the next helper). The uploader's
# name is not in that answer: YouTube's oEmbed gives it, asked beside it. Any song the
# short ask fails on is looked up in full, as a run of yt-dlp does; when that works
# the pass was the trouble: a new one is taken, and after two of those in a row every
# look-up is a full one.
import json
import re
import shutil
import signal
import sys
import threading
import urllib.parse

try:
    import yt_dlp
except ImportError:  # the makers' one-file yt-dlp: a zip of its Python
    sys.path.insert(0, shutil.which("yt-dlp") or "")
    import yt_dlp

IDLE = 60  # seconds with nothing asked before it leaves
LIMIT = 60  # seconds a look-up may take (the strip's `LOOK_UP`)


class Late(BaseException):
    pass


def late(*_):
    raise Late


class Quiet:
    def debug(self, _):
        pass

    warning = error = debug


fmt, visitor = sys.argv[1], sys.argv[2]
base = {"quiet": True, "noplaylist": True, "format": fmt, "logger": Quiet()}
full = yt_dlp.YoutubeDL(base)
short, refused = None, 0


def shortened():
    args = {"skip": ["hls", "dash"], "player_skip": ["webpage", "configs", "initial_data"], "visitor_data": [visitor]}
    return yt_dlp.YoutubeDL({**base, "extractor_args": {"youtube": args}})


def taken(link):
    try:
        with full.urlopen(link) as page:
            found = re.search(r'"VISITOR_DATA":("[^"]+")', page.read().decode("utf-8", "replace"))
        return json.loads(found.group(1)) if found else ""
    except Exception:
        return ""


def channel(link, out):
    try:
        with full.urlopen("https://www.youtube.com/oembed?format=json&url=" + urllib.parse.quote(link, safe="")) as answer:
            out.append(json.load(answer)["author_name"].removesuffix(" - Topic"))
    except Exception:
        pass


def lines(info, name):
    parts = (info["url"], info.get("duration"), info.get("id"), info.get("title"), name or None)
    return "\n".join("NA" if p is None else str(p).replace("\n", " ") for p in parts)


def look(link):
    global visitor, short, refused
    tried = False
    if refused < 2:
        if not visitor:
            visitor, short = taken(link), None
        if visitor:
            short = short or shortened()
            name = []
            asking = threading.Thread(target=channel, args=(link, name), daemon=True)
            asking.start()
            try:
                info = short.extract_info(link, download=False)
                asking.join()
                refused = 0
                return lines(info, name[0] if name else None)
            except Exception:
                tried = True
    info = full.extract_info(link, download=False)
    if tried:
        refused, visitor, short = refused + 1, "", None
    return lines(info, info.get("channel") or info.get("uploader"))


signal.signal(signal.SIGALRM, late)
while True:
    signal.alarm(IDLE)
    try:
        line = sys.stdin.readline()
    except Late:
        break
    if not line:
        break
    link = line.strip()
    if not link:  # a wake (`web.rs` `wake`): the idle clock starts again
        continue
    signal.alarm(LIMIT)
    try:
        reply = {"found": look(link)}
    except Late:
        reply = {"error": "the look-up took too long"}
    except Exception as e:
        reply = {"error": str(e)}
    signal.alarm(0)
    print(json.dumps({**reply, "visitor": visitor}), flush=True)
