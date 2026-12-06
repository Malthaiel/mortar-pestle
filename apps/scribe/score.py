#!/usr/bin/env python3
"""Scribe's test set (Scribe plan step 6): runs `mp-scribe run` on every recording in the
test-set folder and prints the numbers that catch a bad change, so each change to the words
or the voices is scored on every kind of recording, never tuned to one (his rule 2026-12-05).

    python3 apps/scribe/score.py make <a Scribe recording>   # once: builds the set
    python3 apps/scribe/score.py [name ...] [--against FILE]  # runs and scores (all, or some)
    python3 apps/scribe/score.py --rescore [name ...]           # scores the last run's files again
    python3 apps/scribe/score.py test                         # the scorer's own checks

The set lives outside git, in $XDG_DATA_HOME/mp-scribe/test-set/ (people's voices). `make`
copies the given recording in (its third track, everything but Discord, is also the game
sound below) and builds two public meetings into Scribe recordings: the AMI Meeting Corpus
(CC BY 4.0, the AMI Consortium / University of Edinburgh), every person on a headset of their
own and every word typed with its time and speaker. Each headset goes silent outside its own
person's talk (`GATE` around their words): a meeting headset hears the whole room, a headset
on a call only its wearer. Person A's headset is the mic track, the others' together the
Discord track, the game sound the third: ES2004a (17.5 min, 4 people)
clean, and again with the game sound mixed into both speech tracks `NOISY` dB under each
("noisy"); EN2001e's first 20 minutes (5 people: 4 Discord voices). Each meeting's answer key
goes beside it as `<name>.ref.json`. A recording dropped in by hand is scored too.

Every recording (signs, no answer key needed; each caught a step 1 bug):
  w/s      each voice's words per second of its talk (the voice model's): even is good
  in talk  share of a track's words inside that track's heard talk (outside: made up?)
  covered  share of a track's heard talk with a word in it: the engine ends a piece without a
           word of warning when its loop guard fires or its word allowance runs out
  words    words per track, against the last run
  lines    lines per voice on the words page
  loop     the most times one phrase came back to back, and the phrase
With an answer key:
  WER      word error rate per track: (swapped + missing + extra words) / true words
  cpWER    the Discord track's, each voice's words held against the person they best match
           (CHiME-6's who-said-what score): cpWER less WER is about the words on a wrong voice
  voices   voices found / people talking
Cost: time, the most PC memory (the job with its children), processor (cores busy on
average), graphics card memory over what it held before, and its load.

The answer key writes numbers in words and the model in digits, so WER counts those wrong:
compare runs, not one number alone.
"""
import array, bisect, itertools, json, os, re, shutil, subprocess, sys, tempfile, threading, time, wave, zipfile
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.realpath(__file__))
SCRIBE = os.path.join(HERE, '..', '..', 'target', 'release', 'mp-scribe')
SET = os.path.join(os.environ.get('XDG_DATA_HOME') or os.path.expanduser('~/.local/share'), 'mp-scribe', 'test-set')
AGENT = 'MortarPestle/0.1 ( https://github.com/Malthaiel/mortar-pestle )'
AMI = 'https://groups.inf.ed.ac.uk/ami'
KEYS = ('AMICorpusAnnotations/ami_public_manual_1.6.2.zip', 'b56e5babb2496b8795deeeda7e71178d7fbc9963f94276cf2a3f4b56ebbc9f9d')
# Each meeting: the seconds kept (None: all), whether a noisy copy is made too, and each
# headset's SHA-256 over the bytes kept, in channel order (channel 0, person A, is the mic).
MEETINGS = {
    'ES2004a': (None, True, ['abb4917719c6e033b066fbd400b6d37fe46ddd62c89b513f77016a51f54e2ad1', '9be8e84e4ef93ea7eef669470cd6db017856f38f7321e0054199ad7393a1199c',
                       'a4f2f8ea7d965ede2c010e36bfc31c14c7792d07419bd5bc9519c8ddd1c8bc28', '5b3cf59816d5160d77ff00315dc7f6db816c175edb65e0d61691679fae633572']),
    'EN2001e': (1200, False, ['60250610033ba8d6a6618e1c2de0f9f0065838e4b3cf0d492fed71f87bc2007f', '781deec9df9aac718cfd11657b9a85f0eb169dd62540ebefe40795bb97e97251',
                       '45f96c519aa038eaf620cda4344ac40a7619a99f18f7d157bc0b4cb6110b3038', 'a80a30f0be6abbe3954b62ea39e5c08b6920803c1f5ad24ca3c00baa1a1ba348',
                       '939bc99c1325e40f7c3aaa7e957b250164c038371fe9d7d6d3a7283d02fc5469']),
}
NOISY = 5  # dB the game sound sits under each speech track's average loudness, in the noisy copy
HEADER = 44  # the headsets' WAV header; then 16 kHz, 16-bit, one channel: 32000 bytes a second
GATE = 0.5  # seconds of a headset kept round its own person's words


def digest(path):
    return subprocess.run(['sha256sum', path], capture_output=True, text=True, check=True).stdout.split()[0]


def fetch(path, url, sha, keep=None):
    """`url` into `path` (only its first `keep` seconds of sound), checked against `sha`."""
    if os.path.exists(path) and digest(path) == sha:
        return
    # One at a time: the AMI server answers 503 to several at once (2026-12-05).
    cmd = ['curl', '-sSfL', '--retry', '3', '--retry-delay', '5', '-A', AGENT, '-o', path]
    if keep:
        cmd += ['-r', f'0-{HEADER + keep * 32000 - 1}']
    subprocess.run(cmd + [url], check=True)
    if digest(path) != sha:
        sys.exit(f'{path}: not the pinned file')


def answer_key(keys, meeting, keep):
    """Every true word, `[person, start, end, word]` in time order, and the mic's person."""
    with zipfile.ZipFile(keys) as z:
        root = ET.fromstring(z.read('corpusResources/meetings.xml'))
        m = next(m for m in root if m.get('observation') == meeting)
        people = {int(s.get('channel')): s.get('nxt_agent') for s in m.findall('speaker')}
        words = []
        for who in people.values():
            for w in ET.fromstring(z.read(f'words/{meeting}.{who}.words.xml')):
                if w.tag == 'w' and not w.get('punc') and w.get('starttime') and w.text:
                    start = float(w.get('starttime'))
                    end = float(w.get('endtime') or start)
                    if keep is None or end <= keep:
                        words.append([who, start, end, w.text])
    words.sort(key=lambda w: w[1])
    return {'mic': people[0], 'people': people, 'words': words}


def gated(head, own, out):
    """`head` silent but for `GATE` round each of `own` ([start, end] word times)."""
    w = wave.open(head)
    params, sound = w.getparams(), array.array('h')
    sound.frombytes(w.readframes(w.getnframes()))
    end = len(sound) / 16000
    at = 0
    for s, e in merged([(max(0, s - GATE), e + GATE) for s, e in own]) + [[end, end]]:
        cut = min(len(sound), int(s * 16000))
        if cut > at:
            sound[at:cut] = array.array('h', bytes(2 * (cut - at)))
        at = max(at, int(e * 16000))
    o = wave.open(out, 'wb')
    o.setparams(params)
    o.writeframes(sound.tobytes())
    o.close()


def loudness(inputs, chain):
    """The mean loudness (dB) of `chain` (a filter graph ending in its output) over `inputs`."""
    said = subprocess.run(['ffmpeg', '-nostdin', '-hide_banner', *inputs, '-filter_complex', chain + ',volumedetect', '-f', 'null', '-'], capture_output=True, text=True, check=True).stderr
    return float(re.search(r'mean_volume: (-?[\d.]+) dB', said).group(1))


def build(name, heads, game, seconds, noisy):
    """A Scribe recording: tracks mic (the first headset), Discord (the rest), game (looped)."""
    inputs = [a for h in heads for a in ('-i', h)] + ['-stream_loop', '-1', '-i', game]
    g = len(heads)
    others = ''.join(f'[{n}:a]' for n in range(1, g))
    discord = f'{others}amix=inputs={g - 1}:normalize=0'
    sound = f'[{g}:a:2]aformat=sample_rates=16000:channel_layouts=mono'
    if noisy:
        span = ['-t', str(seconds)]
        mic_db = loudness(['-i', heads[0], *span], '[0:a]anull') - loudness([*inputs, *span], sound) - NOISY
        discord_db = loudness([*inputs, *span], discord) - loudness([*inputs, *span], sound) - NOISY
        graph = (f'{sound},asplit=3[g0][g1][g2];[g0]volume={mic_db}dB[gm];[g1]volume={discord_db}dB[gd];'
                 f'[0:a][gm]amix=inputs=2:normalize=0:duration=first[mic];{discord}[d];[d][gd]amix=inputs=2:normalize=0:duration=first[discord]')
    else:
        graph = f'{sound}[g2];[0:a]anull[mic];{discord}[discord]'
    out = os.path.join(SET, f'{name}.mkv')
    subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-y', *inputs, '-filter_complex', graph, '-map', '[mic]', '-map', '[discord]', '-map', '[g2]',
                    '-c:a', 'libopus', '-b:a', '64k', '-t', str(seconds), out], check=True)
    return out


def make(recording):
    dl = os.path.join(SET, 'ami')
    os.makedirs(dl, exist_ok=True)
    game = os.path.join(SET, os.path.basename(recording))
    if os.path.abspath(recording) != game:
        shutil.copy(recording, game)
    keys = os.path.join(dl, os.path.basename(KEYS[0]))
    fetch(keys, f'{AMI}/{KEYS[0]}', KEYS[1])
    for meeting, (keep, noisy_too, shas) in MEETINGS.items():
        heads = []
        for n, sha in enumerate(shas):
            heads.append(os.path.join(dl, f'{meeting}.Headset-{n}.wav'))
            fetch(heads[-1], f'{AMI}/AMICorpusMirror/amicorpus/{meeting}/audio/{meeting}.Headset-{n}.wav', sha, keep)
        seconds = min((os.path.getsize(h) - HEADER) / 32000 for h in heads)
        key = answer_key(keys, meeting, keep)
        with tempfile.TemporaryDirectory() as tmp:
            for n, h in enumerate(heads):
                heads[n] = os.path.join(tmp, os.path.basename(h))
                gated(h, [(w[1], w[2]) for w in key['words'] if w[0] == key['people'][n]], heads[n])
            for name, noisy in [(meeting, False), (f'{meeting} noisy', True)][:1 + noisy_too]:
                print(f'building {name}', flush=True)
                build(name, heads, game, seconds, noisy)
                with open(os.path.join(SET, f'{name}.ref.json'), 'w') as f:
                    json.dump(key, f)


def norm(text):
    """Words to compare: lower case, no marks but the apostrophe, a hyphen splitting."""
    return re.sub(r"[^a-z0-9' ]", ' ', text.lower().replace('-', ' ')).split()


def edits(a, b):
    """The fewest swapped, missing and extra words turning `a` into `b`."""
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        prev, row[0] = row[0], i
        for j, y in enumerate(b, 1):
            prev, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, prev + (x != y))
    return row[-1]


def cpwer(true, found):
    """Each found voice's words against the person they match best, one voice a person; a
    voice or a person left over counts all its words wrong. Both: lists of word lists."""
    n = max(len(true), len(found))
    cost = [[edits(t, f) for f in found] + [len(t)] * (n - len(found)) for t in true]
    cost += [[len(f) for f in found] + [0] * (n - len(found))] * (n - len(true))
    best = min(sum(cost[i][p[i]] for i in range(n)) for p in itertools.permutations(range(n)))
    return best / max(1, sum(map(len, true)))


def loop(tokens):
    """The most times a phrase of 1 to 8 words comes back to back, and the phrase."""
    best = (1, '')
    for n in range(1, 9):
        for i in range(len(tokens) - n):
            k = 1
            while tokens[i + k * n:i + (k + 1) * n] == tokens[i:i + n]:
                k += 1
            if k > best[0]:
                best = (k, ' '.join(tokens[i:i + n]))
    return best


def merged(spans):
    out = []
    for s, e in sorted(spans):
        if out and s <= out[-1][1]:
            out[-1][1] = max(out[-1][1], e)
        else:
            out.append([s, e])
    return out


def inside(t, spans):
    i = bisect.bisect_right([s for s, _ in spans], t) - 1
    return i >= 0 and t <= spans[i][1]


def job(mkv):
    """Runs mp-scribe on `mkv`, measuring it; its detail, or None and the error."""
    stem = mkv[:-4]
    detail = f'{stem}.detail.json'
    card = subprocess.Popen(['nvidia-smi', '--query-gpu=memory.used,utilization.gpu', '--format=csv,noheader,nounits', '-lms', '500'], stdout=subprocess.PIPE, text=True)
    before = float(card.stdout.readline().split(',')[0])
    samples = []
    reader = threading.Thread(target=lambda: samples.extend(tuple(map(float, line.split(','))) for line in card.stdout))
    reader.start()
    began = time.monotonic()
    with open(f'{stem}.log', 'w') as log:
        p = subprocess.Popen([SCRIBE, 'run', mkv, '--detail', detail], stdout=subprocess.DEVNULL, stderr=log)
        # wait4: this job's own use, its children's included (getrusage's would add up every job).
        _, status, use = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    wall = time.monotonic() - began
    card.terminate()
    reader.join()
    said = open(f'{stem}.log').read().splitlines()
    cost = {'seconds': wall, 'ram_gb': use.ru_maxrss / 1e6, 'cores': (use.ru_utime + use.ru_stime) / wall,
            'card_gb': (max((m for m, _ in samples), default=before) - before) / 1024, 'card_load': sum(u for _, u in samples) / max(1, len(samples))}
    if p.returncode:
        return None, cost, said[-1] if said else f'exit {p.returncode}', said
    return json.load(open(detail)), cost, None, said


def scores(mkv, d):
    out = {}
    words = d['words']
    talk = {v: merged(s) for v, s in d['talk'].items()}
    tracks = {'mic': [w for w in words if w['voice'] == 'Me'], 'discord': [w for w in words if w['voice'] != 'Me']}
    heard = {'mic': talk.get('Me', []), 'discord': merged([s for v, ss in talk.items() if v != 'Me' for s in ss])}
    for t, ws in tracks.items():
        ws.sort(key=lambda w: w['start'])
        tokens = [x for w in ws for x in norm(w['word'])]
        mids = sorted((w['start'] + w['end']) / 2 for w in ws)
        said = sum(e - s for s, e in heard[t] if bisect.bisect_left(mids, s) < bisect.bisect_right(mids, e))
        out[t] = {'words': len(tokens), 'in_talk': sum(inside(m, heard[t]) for m in mids) / max(1, len(ws)),
                  'covered': said / max(1e-9, sum(e - s for s, e in heard[t]))}
    page = open(mkv[:-4] + ' - Words.md').read()
    lines = re.findall(r'^\*\*\[[\d:]+\] (.+?):\*\* ', page, re.M)
    out['voices'] = {}
    for v in sorted({w['voice'] for w in words}, key=lambda v: (v != 'Me', len(v), v)):
        mine = [x for w in words if w['voice'] == v for x in norm(w['word'])]
        seconds = sum(e - s for s, e in talk.get(v, []))
        out['voices'][v] = {'wps': len(mine) / seconds if seconds else None, 'lines': lines.count(v), 'loop': loop(mine)}
    ref = mkv[:-4] + '.ref.json'
    if os.path.exists(ref):
        key = json.load(open(ref))
        true = {'mic': [w for w in key['words'] if w[0] == key['mic']], 'discord': [w for w in key['words'] if w[0] != key['mic']]}
        for t in tracks:
            want = [x for w in true[t] for x in norm(w[3])]
            got = [x for w in tracks[t] for x in norm(w['word'])]
            out[t]['wer'] = edits(want, got) / max(1, len(want))
        people = sorted({w[0] for w in true['discord']})
        voices = sorted({w['voice'] for w in tracks['discord']})
        out['discord']['cpwer'] = cpwer([[x for w in true['discord'] if w[0] == p for x in norm(w[3])] for p in people],
                                        [[x for w in tracks['discord'] if w['voice'] == v for x in norm(w['word'])] for v in voices])
        out['discord']['found'] = f'{len(voices)}/{len(people)}'
    return out


def show(name, s, cost, last):
    def was(*path, pct=False):
        v = last
        for p in path:
            v = (v or {}).get(p)
        return '' if v is None else f' ({v:.1%})' if pct else f' ({v})'
    print(f'\n{name}')
    if cost:
        print(f'  cost     {cost["seconds"]:.0f} s, PC memory {cost["ram_gb"]:.1f} GB, processor {cost["cores"]:.1f} cores, card +{cost["card_gb"]:.1f} GB at {cost["card_load"]:.0f}%')
    for t in ('mic', 'discord'):
        r = s[t]
        extra = ''.join(f'  {k} {r[k]:.1%}{was(t, k, pct=True)}' for k in ('wer', 'cpwer') if k in r)
        found = f'  voices {r["found"]}' if 'found' in r else ''
        print(f'  {t:8} words {r["words"]}{was(t, "words")}{extra}  in talk {r["in_talk"]:.1%}  covered {r["covered"]:.1%}{found}')
    for v, r in s['voices'].items():
        wps = f'{r["wps"]:.1f} w/s' if r['wps'] else 'no talk'
        rep = f'  loop {r["loop"][0]}x "{r["loop"][1]}"' if r['loop'][0] > 2 else ''
        print(f'  {v:8} {wps}, {r["lines"]} lines{rep}')


def run(names, against, rescore=False):
    last = json.load(open(against)) if os.path.exists(against) else {}
    mkvs = sorted(f for f in os.listdir(SET) if f.endswith('.mkv') and (not names or f[:-4] in names))
    if not mkvs:
        sys.exit(f'no recordings in {SET}: run `score.py make <a Scribe recording>` first')
    results = json.load(open(os.path.join(SET, 'last.json'))) if os.path.exists(os.path.join(SET, 'last.json')) else {}
    for f in mkvs:
        if rescore:
            s = scores(os.path.join(SET, f), json.load(open(os.path.join(SET, f[:-4] + '.detail.json'))))
            show(f, s, None, last.get(f))
            continue
        print(f'running {f}', flush=True)
        d, cost, error, said = job(os.path.join(SET, f))
        for line in said:
            if line.startswith('mp-scribe: ') and line.endswith(' s'):
                print('  ' + line[len('mp-scribe: '):])
        if error:
            print(f'\n{f}\n  FAILED: {error}')
            continue
        s = scores(os.path.join(SET, f), d)
        show(f, s, cost, last.get(f))
        results[f] = s
    with open(os.path.join(SET, 'last.json'), 'w') as out:
        json.dump(results, out, indent=1)


def test():
    assert norm("Don't-stop, OK?") == ["don't", 'stop', 'ok']
    assert edits('a b c'.split(), 'a x c d'.split()) == 2
    assert edits([], ['a']) == 1 and edits(['a'], []) == 1
    # Two voices swapped against the people: no cost; a third, extra voice: all its words.
    assert cpwer([['a', 'b'], ['c']], [['c'], ['a', 'b']]) == 0
    assert cpwer([['a', 'b'], ['c']], [['c'], ['a', 'b'], ['d', 'e']]) == 2 / 3
    # One voice for two people: the second person's words all missing.
    assert cpwer([['a', 'b'], ['c']], [['a', 'b', 'c']]) == 2 / 3
    assert loop('so go go go now'.split()) == (3, 'go')
    assert loop('i see it i see it i see it'.split()) == (3, 'i see it')
    assert merged([(3, 4), (0, 1), (0.5, 2)]) == [[0, 2], [3, 4]]
    assert inside(1.5, [[0, 2], [3, 4]]) and not inside(2.5, [[0, 2], [3, 4]])
    # A headset kept only round its own words: 0.5 s each side.
    with tempfile.TemporaryDirectory() as d:
        o = wave.open(f'{d}/h.wav', 'wb')
        o.setnchannels(1), o.setsampwidth(2), o.setframerate(16000)
        o.writeframes(array.array('h', [7] * 64000).tobytes())
        o.close()
        gated(f'{d}/h.wav', [(1.0, 1.5)], f'{d}/g.wav')
        g = array.array('h', wave.open(f'{d}/g.wav').readframes(64000))
        assert len(g) == 64000 and set(g[:8000]) == {0} and set(g[8000:32000]) == {7} and set(g[32000:]) == {0}
    print('ok')


if __name__ == '__main__':
    args = sys.argv[1:]
    if args[:1] == ['test']:
        test()
    elif args[:1] == ['make'] and len(args) == 2:
        make(args[1])
    else:
        against = os.path.join(SET, 'last.json')
        if '--against' in args:
            i = args.index('--against')
            against = args[i + 1]
            del args[i:i + 2]
        rescore = '--rescore' in args
        run([a for a in args if a != '--rescore'], against, rescore)
