"""Upstream watch: what the two originals published since the fork's baselines.

Compares the baselines in FORK_CHANGES.md against releases, dev, branches, pull
requests and issues of koeves/dreist and koeves/dreist-commons, and links each
finding to a ledger area. Read-only: it never merges, rebases or moves a base.

    python scripts/upstream_report.py [--out target/upstream-report.md]

Access errors are reported as errors, never as an empty list.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request

API = "https://api.github.com"
REPOS = {
    "app": "koeves/dreist",
    "commons": "koeves/dreist-commons",
}
# Ledger area by the paths a change touches or the words its title carries.
AREAS = [
    ("Host loop / sequencer", ("sequencer.rs", "engine.rs", "host loop", "first step", "loop")),
    ("Layer modes", ("doc.rs", "playback", "choke", "cut mode", "layer")),
    ("Pattern View", ("pattern.rs", "pattern", "grid", "scroll")),
    ("Browser / drives", ("browser.rs", "filefind.rs", "drive", "browser", "folder")),
    ("Slicer", ("slicer", "slice", "rex")),
    ("FL Studio compatibility", ("flp", "fl studio", "preset extract")),
    ("Menus / UI toolkit", ("menu.rs", "dreist-gui", "menu", "repaint")),
    ("Modulation displays", ("livemod", "live-mark", "modulat")),
]


def get(path, token=None):
    req = urllib.request.Request(API + path)
    req.add_header("Accept", "application/vnd.github+json")
    req.add_header("User-Agent", "bilduks-upstream-watch")
    if token:
        req.add_header("Authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return json.loads(r.read().decode()), None
    except urllib.error.HTTPError as e:
        detail = e.read().decode()[:200]
        return None, f"HTTP {e.code}: {detail}"
    except Exception as e:
        return None, str(e)


def credential():
    """The token Git already stores, if any; the report works without one."""
    env = dict(os.environ, GIT_TERMINAL_PROMPT="0", GCM_INTERACTIVE="never")
    try:
        p = subprocess.run(["git", "credential", "fill"], input="protocol=https\nhost=github.com\n\n",
                           capture_output=True, text=True, env=env, timeout=30)
    except Exception:
        return None
    for line in p.stdout.splitlines():
        if line.startswith("password="):
            return line[len("password="):]
    return None


def baselines(root):
    """The two base SHAs and the adopted-upstream SHAs from the ledger."""
    text = open(os.path.join(root, "FORK_CHANGES.md"), encoding="utf-8").read()
    bases = {}
    for line in text.splitlines():
        m = re.match(r"\|\s*(app|commons)\b.*\|\s*`?([0-9a-f]{40})`?\s*\|", line)
        if m:
            bases[m.group(1)] = m.group(2)
    known = set(re.findall(r"\b([0-9a-f]{7,40})\b", text))
    return bases, known, text


def areas_for(paths, title):
    hay = " ".join(paths).lower() + " " + title.lower()
    return [name for name, words in AREAS if any(w in hay for w in words)] or ["other"]


def collect(repo, base, token, known):
    """One repository's findings, keyed so a repeat run adds no duplicates."""
    items, errors = {}, []

    def add(kind, key, row):
        items[(kind, key)] = row

    rel, err = get(f"/repos/{repo}/releases?per_page=30", token)
    if err:
        errors.append(f"releases: {err}")
    else:
        for r in rel:
            add("release", r["tag_name"], {"title": r["name"] or r["tag_name"], "sha": r.get("target_commitish", ""),
                                           "url": r["html_url"], "state": "published " + (r.get("published_at") or ""),
                                           "areas": areas_for([], r["name"] or r["tag_name"])})
    if base:
        cmp_, err = get(f"/repos/{repo}/compare/{base}...dev", token)
        if err:
            errors.append(f"compare dev: {err}")
        else:
            for c in cmp_.get("commits", []):
                sha = c["sha"]
                add("dev commit", sha[:7], {"title": c["commit"]["message"].splitlines()[0], "sha": sha,
                                            "url": c["html_url"],
                                            "state": "adopted" if sha[:7] in known or sha in known else "on dev, not released",
                                            "areas": areas_for([f["filename"] for f in c.get("files", [])], c["commit"]["message"])})
            if cmp_.get("status") == "identical" or not cmp_.get("commits"):
                add("dev", base[:7], {"title": "dev is at the baseline", "sha": base, "url": cmp_.get("html_url", ""),
                                      "state": "no change", "areas": ["other"]})
    prs, err = get(f"/repos/{repo}/pulls?state=open&per_page=100", token)
    if err:
        errors.append(f"pull requests: {err}")
    else:
        for p in prs:
            files, ferr = get(f"/repos/{repo}/pulls/{p['number']}/files?per_page=100", token)
            paths = [f["filename"] for f in files] if not ferr else []
            if ferr:
                errors.append(f"PR #{p['number']} files: {ferr}")
            sha = p["head"]["sha"]
            adopted = sha in known or sha[:7] in known
            add("PR", p["number"], {"title": p["title"], "sha": sha, "url": p["html_url"],
                                    "state": ("adopted; " if adopted else "") + "open, " + ("draft" if p["draft"] else "ready") + ", head " + p["head"]["ref"],
                                    "areas": areas_for(paths, p["title"])})
    issues, err = get(f"/repos/{repo}/issues?state=open&per_page=100", token)
    if err:
        errors.append(f"issues: {err}")
    else:
        for i in issues:
            if "pull_request" in i:
                continue
            add("issue", i["number"], {"title": i["title"], "sha": "", "url": i["html_url"],
                                       "state": "open, labels: " + (", ".join(l["name"] for l in i["labels"]) or "none"),
                                       "areas": areas_for([], i["title"])})
    br, err = get(f"/repos/{repo}/branches?per_page=100", token)
    if err:
        errors.append(f"branches: {err}")
    else:
        for b in br:
            if b["name"] in ("main", "dev"):
                continue
            sha = b["commit"]["sha"]
            adopted = sha in known or sha[:7] in known
            add("branch", b["name"], {"title": b["name"], "sha": sha, "url": f"https://github.com/{repo}/tree/{b['name']}",
                                      "state": ("adopted; " if adopted else "") + "branch", "areas": areas_for([], b["name"])})
    return items, errors


def report(root, token):
    bases, known, _ = baselines(root)
    lines = ["# Upstream watch", "",
             "Baselines from `FORK_CHANGES.md`; read-only, nothing is merged or moved.", ""]
    all_errors = []
    for kind, repo in REPOS.items():
        base = bases.get(kind)
        lines += [f"## {repo} ({kind})", "", f"Baseline: `{base or 'not in the ledger'}`", ""]
        items, errors = collect(repo, base, token, known)
        all_errors += [f"{repo}: {e}" for e in errors]
        if not items:
            lines += ["No findings.", ""]
        for (cat, key), row in sorted(items.items(), key=lambda kv: (kv[0][0], str(kv[0][1]))):
            mark = " **adopted**" if row["state"].startswith("adopted") else ""
            lines.append(f"- **{cat} {key}** — {row['title']}{mark}")
            lines.append(f"  - areas: {', '.join(row['areas'])}; state: {row['state']}")
            if row["sha"]:
                lines.append(f"  - sha: `{row['sha']}`")
            lines.append(f"  - {row['url']}")
        lines.append("")
    lines += ["## Access errors", ""]
    lines += [f"- {e}" for e in all_errors] or ["- none"]
    lines += ["", "## What to do with a finding", "",
              "1. Start from a failing test; if a published fix solves it, adopt the release and drop the local duplicate.",
              "2. Release commons first, then bump the app's submodule to the tag.",
              "3. Update the same ledger row: test, source, removal condition.", ""]
    return "\n".join(lines), all_errors


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", help="write the Markdown here (default: stdout)")
    ap.add_argument("--root", default=os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    a = ap.parse_args()
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN") or credential()
    text, errors = report(a.root, token)
    if a.out:
        os.makedirs(os.path.dirname(os.path.abspath(a.out)), exist_ok=True)
        with open(a.out, "w", encoding="utf-8") as f:
            f.write(text)
        print("written:", a.out)
    else:
        print(text)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
