#!/usr/bin/env python3
"""أداة إصدار VideoForge — Python 3 القياسي فقط (بلا pip).

لا تبني شيئاً محلياً: تحدّث رقم الإصدار في src-tauri/tauri.conf.json فقط،
تنشئ commit و tag، ترفعهما، ثم تتابع تشغيل GitHub Actions وتنزّل النواتج.
البناء والتوقيع يحدثان في Actions (workflow: release.yml).

أمثلة:
    python build-release.py                  # يرفع رقم الإصدار (patch) ويصدر
    python build-release.py --version 0.2.0  # إصدار محدد
    python build-release.py --dry-run        # عرض الخطة بلا أي تعديل أو رفع
    python build-release.py --no-watch       # يرفع فقط ويعود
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

ROOT = Path(__file__).resolve().parent
CONFIG = ROOT / "src-tauri" / "tauri.conf.json"
BRANCH = "main"
WORKFLOW = "release.yml"
PLACEHOLDER = "REPLACE_WITH_TAURI_SIGNER_PUBLIC_KEY"
VERSION_PATTERN = re.compile(r'^(\d+)\.(\d+)\.(\d+)$')
CONFIG_VERSION = re.compile(r'("version"\s*:\s*")([^"]*)(")')


class ReleaseError(RuntimeError):
    """خطأ في الإصدار برسالة عربية."""


def run(*args: str, check: bool = True) -> subprocess.CompletedProcess:
    result = subprocess.run(
        args,
        cwd=ROOT,
        text=True,
        encoding="utf-8",
        errors="replace",
        capture_output=True,
    )
    if check and result.returncode != 0:
        detail = (result.stderr or result.stdout).strip()
        raise ReleaseError(f"فشل الأمر `{' '.join(args)}`:\n{detail}")
    return result


def git(*args: str, check: bool = True) -> subprocess.CompletedProcess:
    return run("git", *args, check=check)


def read_config() -> str:
    if not CONFIG.is_file():
        raise ReleaseError(f"لم يُعثر على {CONFIG}")
    return CONFIG.read_text(encoding="utf-8")


def current_version(text: str) -> str:
    match = CONFIG_VERSION.search(text)
    if not match:
        raise ReleaseError("لم أجد حقل version في src-tauri/tauri.conf.json")
    return match.group(2)


def parse_version(value: str) -> tuple[int, int, int]:
    match = VERSION_PATTERN.match(value)
    if not match:
        raise ReleaseError(f"الإصدار «{value}» ليس بصيغة X.Y.Z")
    return tuple(int(part) for part in match.groups())


def bump_patch(version: str) -> str:
    major, minor, patch = parse_version(version)
    return f"{major}.{minor}.{patch + 1}"


def replace_version(text: str, version: str) -> str:
    updated, count = CONFIG_VERSION.subn(
        lambda match: match.group(1) + version + match.group(3),
        text,
        count=1,
    )
    if count != 1:
        raise ReleaseError("تعذّر تحديث حقل version")
    return updated


def check_signing_key(text: str, blocking: bool) -> None:
    if PLACEHOLDER not in text:
        return
    hint = (
        "مفتاح تحديث Tauri غير مضبوط (plugins.updater.pubkey ما زال "
        f"{PLACEHOLDER}).\n"
        "ولّد زوج المفاتيح مرة واحدة:\n"
        "  cargo tauri signer generate -w %USERPROFILE%/.tauri/videoforge.key\n"
        "ثم ضع المفتاح العام (ملف .key.pub) في plugins.updater.pubkey، وأضف\n"
        "الأسرار TAURI_SIGNING_PRIVATE_KEY و TAURI_SIGNING_PRIVATE_KEY_PASSWORD\n"
        "إلى المستودع قبل الإصدار."
    )
    if blocking:
        raise ReleaseError(hint)
    print("[تنبيه] " + hint.replace("\n", "\n         "))


def check_repo_state() -> None:
    status = git("status", "--porcelain").stdout.strip()
    if status:
        raise ReleaseError(
            "شجرة العمل غير نظيفة — اعمل commit للتغييرات أو استخدم --dry-run:\n"
            + status
        )
    branch = git("rev-parse", "--abbrev-ref", "HEAD").stdout.strip()
    if branch != BRANCH:
        raise ReleaseError(f"الإصدار يُنشأ من الفرع {BRANCH} فقط (الفرع الحالي: {branch})")


def require_gh() -> None:
    if shutil.which("gh") is None:
        raise ReleaseError("لم أجد gh — ثبّته أو استخدم --no-watch ثم تابع يدوياً")


def latest_run(commit: str) -> dict | None:
    result = run(
        "gh",
        "run",
        "list",
        "--workflow",
        WORKFLOW,
        "--limit",
        "20",
        "--json",
        "databaseId,headSha,status,conclusion,url",
        check=False,
    )
    if result.returncode != 0:
        raise ReleaseError(f"تعذّر قراءة تشغيلات Actions:\n{result.stderr.strip()}")
    try:
        runs = json.loads(result.stdout or "[]")
    except json.JSONDecodeError as error:
        raise ReleaseError(f"رد gh غير مفهوم: {error}") from error
    for item in runs:
        if item.get("headSha") == commit:
            return item
    return None


def watch_run(commit: str, timeout_minutes: int = 60) -> dict:
    deadline = time.time() + timeout_minutes * 60
    known = None
    while time.time() < deadline:
        run_info = latest_run(commit)
        if run_info is None:
            time.sleep(5)
            continue
        known = run_info
        if run_info.get("status") == "completed":
            return run_info
        time.sleep(20)
    if known is None:
        raise ReleaseError("لم يظهر أي تشغيل للإصدار — تحقّق من صفحة Actions")
    raise ReleaseError(f"التشغيل ما زال جارياً: {known.get('url')}")


def download_artifacts(run_id: int) -> None:
    target = ROOT / "artifacts"
    target.mkdir(exist_ok=True)
    result = run(
        "gh",
        "run",
        "download",
        str(run_id),
        "--dir",
        str(target),
        check=False,
    )
    if result.returncode != 0:
        print("[تنبيه] تعذّر تنزيل النواتج: " + result.stderr.strip())
        return
    files = sorted(path.name for path in target.rglob("*") if path.is_file())
    print("نُزّلت النواتج إلى artifacts/:")
    for name in files:
        print(f"  - {name}")


def main() -> int:
    # طرفية ويندوز الافتراضية ليست UTF-8؛ نجبر الترميز حتى تظهر الرسائل العربية.
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8", errors="replace")

    parser = argparse.ArgumentParser(description="إصدار VideoForge عبر GitHub Actions")
    parser.add_argument("--version", help="رقم الإصدار الجديد X.Y.Z (افتراضياً patch+1)")
    parser.add_argument("--dry-run", action="store_true", help="عرض الخطة فقط")
    parser.add_argument("--no-watch", action="store_true", help="عدم متابعة Actions")
    parser.add_argument("--yes", action="store_true", help="بلا سؤال تأكيد")
    args = parser.parse_args()

    text = read_config()
    old_version = current_version(text)
    new_version = args.version or bump_patch(old_version)
    if parse_version(new_version) <= parse_version(old_version):
        raise ReleaseError(
            f"الإصدار الجديد {new_version} يجب أن يكون أكبر من الحالي {old_version}"
        )
    tag = f"v{new_version}"

    print(f"الإصدار الحالي: {old_version}")
    print(f"الإصدار الجديد: {new_version} (tag: {tag})")
    check_signing_key(text, blocking=not args.dry_run)

    if git("rev-parse", "-q", "--verify", f"refs/tags/{tag}", check=False).returncode == 0:
        raise ReleaseError(f"الوسم {tag} موجود بالفعل")

    if args.dry_run:
        print("خطة الإصدار (dry-run، لن يُعدَّل أو يُرفع شيء):")
        print(f"  1) تحديث version في src-tauri/tauri.conf.json إلى {new_version}")
        print(f'  2) git commit -m "chore(release): {tag}"')
        print(f"  3) git tag -a {tag}")
        print(f"  4) git push origin {BRANCH} && git push origin {tag}")
        print(f"  5) متابعة workflow {WORKFLOW} وتنزيل النواتج إلى artifacts/")
        return 0

    check_repo_state()

    if not args.yes:
        answer = input(f"أكمل الإصدار {tag}؟ [y/N] ").strip().lower()
        if answer not in ("y", "yes"):
            print("أُلغي الإصدار.")
            return 1

    CONFIG.write_text(replace_version(text, new_version), encoding="utf-8")
    git("add", "src-tauri/tauri.conf.json")
    git(
        "commit",
        "-m",
        f"chore(release): {tag}",
        "-m",
        "Bump src-tauri version for the tagged release build.",
    )
    git("tag", "-a", tag, "-m", f"VideoForge {tag}")
    git("push", "origin", BRANCH)
    git("push", "origin", tag)
    print(f"رُفع {tag}. البناء والتوقيع يجريان في Actions.")

    if args.no_watch:
        print(f"تابع يدوياً: gh run list --workflow {WORKFLOW}")
        return 0

    require_gh()
    commit = git("rev-parse", "HEAD").stdout.strip()
    print("في انتظار بدء التشغيل…")
    run_info = watch_run(commit)
    run_id = int(run_info["databaseId"])
    conclusion = run_info.get("conclusion")
    print(f"انتهى التشغيل: {run_info.get('url')} ({conclusion})")
    if conclusion != "success":
        raise ReleaseError(
            f"فشل الإصدار ({conclusion}).\n"
            f"للتفاصيل: gh run view {run_id} --log-failed"
        )
    download_artifacts(run_id)
    print(f"تم إصدار {tag} بنجاح.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except ReleaseError as error:
        print(f"خطأ: {error}", file=sys.stderr)
        sys.exit(1)
