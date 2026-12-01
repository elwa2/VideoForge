#!/usr/bin/env python3
"""بناء نسخة محمولة (portable) من VideoForge عبر GitHub Actions.

لا يبني شيئاً محلياً — قاعدة المشروع تمنع cargo build محلياً. السكربت يدفع تعديلاتك،
ينتظر CI، ينزّل الـ artifact، ثم يبني مجلداً محمولاً جاهزاً للتشغيل:

    VideoForge-portable/     (المجلد الافتراضي: artifacts/VideoForge-portable)
        VideoForge.exe
        WebView2Loader.dll   (نسخة x64 فقط؛ أي معمارية أخرى تعطي خطأ 0xc000007b)
        ui/                  (الواجهة الساكنة — التطبيق يقرأها من بجانب الـ exe)
        resources/ffmpeg.exe (اختياري، إن كان ffmpeg موجوداً على جهازك)

كل تشغيل يعيد بناء نفس المجلد ويستبدل النسخة السابقة (لا بقايا ولا نسخ مكررة)،
ويتحقق قبل التسليم أن الـ exe والـ DLL معماريتهما x64 وأن ui/ مكتملة.

الاستخدام:
    python build-portable.py                  # أنشئ/حدّث النسخة في مكانها
    python build-portable.py -m "رسالة الدفع"  # رسالة commit مخصّصة
    python build-portable.py --force          # أعد البناء ولو لا توجد تغييرات
    python build-portable.py --ui-only        # عدّلت ui/ فقط: حدّث المجلد بلا CI
    python build-portable.py --out DIR        # مجلد الإخراج

ملاحظة: تعديل `ui/` لا يحتاج إعادة بناء Rust أصلاً، لأن التطبيق يقرأها من القرص.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import NoReturn

# طباعة عربية سليمة على طرفية Windows (codepage قد لا يكون UTF-8).
for stream in (sys.stdout, sys.stderr):
    if hasattr(stream, "reconfigure"):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except (ValueError, OSError):
            pass

REPO_ROOT = Path(__file__).resolve().parent
DEFAULT_OUT = REPO_ROOT / "artifacts" / "VideoForge-portable"
STATE_FILE = REPO_ROOT / "artifacts" / ".portable-build.json"
REMOTE = "elwa2/VideoForge"
WORKFLOW = "ci.yml"
ARTIFACT = "videoforge-windows-gnu"
BRANCH = "main"
WAIT_LIMIT_SECONDS = 45 * 60
POLL_SECONDS = 15
PE_MACHINE_X64 = 0x8664  # IMAGE_FILE_MACHINE_AMD64


def log(message: str) -> None:
    print(message, flush=True)


def fail(message: str, code: int = 1) -> NoReturn:
    print(f"خطأ: {message}", file=sys.stderr, flush=True)
    raise SystemExit(code)


def run(args: list[str], *, check: bool = True, env: dict[str, str] | None = None) -> str:
    """يشغّل أمراً ويعيد خرجه؛ يرفع الخطأ لو فشل والأمر مطلوب نجاحه."""
    result = subprocess.run(
        args,
        cwd=str(REPO_ROOT),
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        env=env,
    )
    if check and result.returncode != 0:
        detail = (result.stderr or result.stdout or "").strip()
        fail(f"فشل الأمر: {' '.join(args)}\n{detail}")
    return (result.stdout or "").strip()


def gh_token() -> str:
    """توكن gh من مخزن git credentials (نفس أسلوب AGENTS.md، ولا يُطبع)."""
    result = subprocess.run(
        ["git", "credential", "fill"],
        cwd=str(REPO_ROOT),
        input="protocol=https\nhost=github.com\n\n",
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    for line in result.stdout.splitlines():
        if line.startswith("password="):
            token = line[len("password=") :].strip()
            if token:
                return token
    fail("لم أجد توكن GitHub في git credentials. شغّل `gh auth login` أو اضبط GH_TOKEN.")
    raise AssertionError("unreachable")


def gh(args: list[str], token: str) -> str:
    env = dict(os.environ)
    env["GH_TOKEN"] = token
    env["GH_NO_UPDATE_NOTIFIER"] = "1"
    return run(["gh", *args], env=env)


def git_sha(rev: str = "HEAD") -> str:
    return run(["git", "rev-parse", rev])


def load_state() -> dict:
    if STATE_FILE.is_file():
        try:
            return json.loads(STATE_FILE.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            return {}
    return {}


def save_state(sha: str) -> None:
    STATE_FILE.parent.mkdir(parents=True, exist_ok=True)
    STATE_FILE.write_text(
        json.dumps({"sha": sha, "built_at": time.strftime("%Y-%m-%d %H:%M:%S")}, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )


def changed_files(since_sha: str | None) -> list[str]:
    """الملفات المتغيرة: في شجرة العمل + منذ آخر بناء ناجح."""
    paths: set[str] = set()
    # `ls-files` يعيد المسارات وحدها بلا بادئة حالة، فيتفادى أي خلل في تفكيك --porcelain.
    for line in run(["git", "ls-files", "-m", "-o", "--exclude-standard"]).splitlines():
        if line.strip():
            paths.add(line.strip().replace("\\", "/"))
    if since_sha:
        exists = subprocess.run(
            ["git", "cat-file", "-e", f"{since_sha}^{{commit}}"],
            cwd=str(REPO_ROOT),
            capture_output=True,
        )
        if exists.returncode == 0:
            for line in run(["git", "diff", "--name-only", since_sha, "HEAD"]).splitlines():
                if line.strip():
                    paths.add(line.strip().replace("\\", "/"))
    return sorted(paths)


def only_ui(paths: list[str]) -> bool:
    return bool(paths) and all(p.replace("\\", "/").startswith("ui/") for p in paths)


def commit_and_push(message: str) -> None:
    dirty = run(["git", "status", "--porcelain"])
    if not dirty:
        log("• لا توجد تغييرات غير مدفوعة.")
    else:
        log(f"• أدفع {len(dirty.splitlines())} ملفاً متغيّراً…")
        run(["git", "add", "-A"])
        run(["git", "commit", "-m", message])
    run(["git", "push", "-q", "origin", BRANCH])
    log(f"• مدفوع إلى {BRANCH} على {git_sha()[:7]}.")


def find_run(token: str, sha: str, *, trigger: bool) -> int:
    """يجد run لـ ci.yml على هذا الـ commit، ويشغّله يدوياً لو لم يظهر (تغييرات .md فقط)."""
    deadline = time.time() + 120
    while time.time() < deadline:
        listing = gh(
            ["run", "list", "--repo", REMOTE, "--workflow", WORKFLOW, "--limit", "10",
             "--json", "databaseId,headSha,status,conclusion"],
            token,
        )
        runs = json.loads(listing or "[]")
        for entry in runs:
            if entry.get("headSha") == sha:
                return int(entry["databaseId"])
        time.sleep(10)
    log("• لم يظهر تشغيل تلقائي لهذا الـ commit، أشغّل ci.yml يدوياً…")
    gh(["workflow", "run", WORKFLOW, "--repo", REMOTE, "--ref", BRANCH], token)
    time.sleep(20)
    listing = gh(
        ["run", "list", "--repo", REMOTE, "--workflow", WORKFLOW, "--limit", "5",
         "--json", "databaseId,headSha"],
        token,
    )
    runs = json.loads(listing or "[]")
    for entry in runs:
        if entry.get("headSha") == sha:
            return int(entry["databaseId"])
    if not runs:
        fail("تعذّر العثور على أي تشغيل لـ ci.yml.")
    return int(runs[0]["databaseId"])


def wait_run(token: str, run_id: int) -> None:
    log(f"• أتابع الـ run {run_id} …")
    started = time.time()
    while True:
        status = gh(["run", "view", str(run_id), "--repo", REMOTE, "--json", "status,conclusion",
                     "--jq", '.status + " " + .conclusion'], token)
        if status.startswith("completed"):
            if "success" in status:
                log(f"• CI نجح بعد {int(time.time() - started)} ثانية.")
                return
            jobs = gh(["run", "view", str(run_id), "--repo", REMOTE, "--json", "jobs",
                       "--jq", '.jobs[0].databaseId'], token)
            tail = ""
            if jobs.strip():
                tail = gh(["run", "view", "--job", jobs.strip(), "--repo", REMOTE, "--log"], token) or ""
            lines = tail.splitlines()[-60:]
            log("\n".join(lines))
            fail(f"CI فشل: https://github.com/{REMOTE}/actions/runs/{run_id}")
        if time.time() - started > WAIT_LIMIT_SECONDS:
            fail(f"تجاوزت مدة الانتظار: https://github.com/{REMOTE}/actions/runs/{run_id}")
        elapsed = int(time.time() - started)
        print(f"\r  … {elapsed}s", end="", flush=True)
        time.sleep(POLL_SECONDS)


def download_artifact(token: str, run_id: int) -> Path:
    temp_dir = Path(tempfile.mkdtemp(prefix="vf-portable-"))
    log("• أنزّل الـ artifact…")
    gh(["run", "download", str(run_id), "--repo", REMOTE, "-n", ARTIFACT, "-D", str(temp_dir)], token)
    return temp_dir


def copy_ui(out_dir: Path) -> None:
    source = REPO_ROOT / "ui"
    if not (source / "index.html").is_file():
        fail("مجلد ui/ غير موجود في المستودع.")
    target = out_dir / "ui"
    if target.exists():
        shutil.rmtree(target)
    shutil.copytree(source, target)


def copy_ffmpeg(out_dir: Path) -> str | None:
    """ffmpeg اختياري: يضعه السكربت في resources/ ليجده التطبيق بجانب الـ exe."""
    candidates: list[Path] = []
    explicit = os.environ.get("VIDEOFORGE_FFMPEG", "").strip()
    if explicit:
        candidates.append(Path(explicit))
    found = shutil.which("ffmpeg")
    if found:
        candidates.append(Path(found))
    for candidate in candidates:
        if candidate.is_file():
            target_dir = out_dir / "resources"
            target_dir.mkdir(parents=True, exist_ok=True)
            shutil.copy2(candidate, target_dir / "ffmpeg.exe")
            return str(target_dir / "ffmpeg.exe")
    return None


def pe_machine(path: Path) -> int | None:
    """معمارية ملف PE، أو None لو لم يكن ملفاً تنفيذياً صالحاً.

    نسخة الـ artifact قد تحتوي WebView2Loader.dll بمعمارية arm64/x86؛ وضعه بجانب exe x64
    يمنع التشغيل بخطأ 0xc000007b، فنفحص الرأس قبل النسخ.
    """
    try:
        with path.open("rb") as handle:
            header = handle.read(0x40)
            if len(header) < 0x40 or header[:2] != b"MZ":
                return None
            offset = int.from_bytes(header[0x3C:0x40], "little")
            handle.seek(offset)
            signature_and_machine = handle.read(6)
    except OSError:
        return None
    if len(signature_and_machine) < 6 or signature_and_machine[:4] != b"PE\0\0":
        return None
    return int.from_bytes(signature_and_machine[4:6], "little")


def folder_problems(out_dir: Path) -> list[str]:
    """ما ينقص النسخة الموجودة (قائمة فارغة = نسخة سليمة جاهزة للتشغيل)."""
    problems: list[str] = []
    exe = out_dir / "VideoForge.exe"
    dll = out_dir / "WebView2Loader.dll"
    if not exe.is_file():
        problems.append("VideoForge.exe غير موجود")
    elif pe_machine(exe) != PE_MACHINE_X64:
        problems.append("VideoForge.exe ليس x64")
    if not dll.is_file():
        problems.append("WebView2Loader.dll غير موجود")
    elif pe_machine(dll) != PE_MACHINE_X64:
        problems.append("WebView2Loader.dll ليس x64 (يسبب 0xc000007b)")
    if not (out_dir / "ui" / "index.html").is_file():
        problems.append("مجلد ui/ غير مكتمل")
    return problems


def clean_output(out_dir: Path) -> None:
    """يفرّغ محتوى المجلد ويبقي المجلد نفسه (فأي اختصار أو مسار سابق يظل صالحاً)."""
    if not out_dir.exists():
        return
    for entry in out_dir.iterdir():
        try:
            if entry.is_dir() and not entry.is_symlink():
                shutil.rmtree(entry)
            else:
                entry.unlink()
        except OSError as error:
            fail(
                f"تعذّر استبدال {entry.name}: {error}\n"
                "أغلق VideoForge إن كان مفتوحاً (الملف يكون مشغولاً) ثم أعد المحاولة."
            )


def assemble(exe_source: Path, out_dir: Path) -> None:
    """يبني النسخة في مجلد مؤقت ثم يستبدل به المجلد القديم، فلا تبقى بقايا نسخة سابقة."""
    staging = out_dir.with_name(out_dir.name + ".new")
    clean_output(staging)
    staging.mkdir(parents=True, exist_ok=True)

    exe = exe_source / "VideoForge.exe"
    if not exe.is_file():
        found = sorted(exe_source.glob("*.exe"))
        if not found:
            fail(f"لا يوجد exe داخل {exe_source}")
        exe = found[0]
    shutil.copy2(exe, staging / "VideoForge.exe")

    if pe_machine(staging / "VideoForge.exe") != PE_MACHINE_X64:
        fail("الـ exe في الـ artifact ليس x64؛ لا تشغّله على Windows x64.")

    dll = next(iter(exe_source.glob("WebView2Loader.dll")), None)
    if dll is None:
        log("! تحذير: WebView2Loader.dll غير موجود في الـ artifact.")
    elif pe_machine(dll) != PE_MACHINE_X64:
        fail(
            "WebView2Loader.dll في الـ artifact معماريته ليست x64 (يسبب خطأ 0xc000007b).\n"
            "أعد البناء بعد تحديث ci.yml، أو ضع نسخة x64 منه بجانب الـ exe."
        )
    else:
        shutil.copy2(dll, staging / "WebView2Loader.dll")

    copy_ui(staging)
    ffmpeg = copy_ffmpeg(staging)

    # الاستبدال: نمسح محتوى المجلد القديم ونضع النسخة الجديدة في نفس المكان.
    clean_output(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    for entry in sorted(staging.iterdir()):
        shutil.move(str(entry), str(out_dir / entry.name))
    shutil.rmtree(staging, ignore_errors=True)

    problems = folder_problems(out_dir)
    if problems:
        fail("النسخة الناتجة غير سليمة: " + "، ".join(problems))

    report(out_dir, ffmpeg is not None)


def report(out_dir: Path, has_ffmpeg: bool) -> None:
    total = sum(p.stat().st_size for p in out_dir.rglob("*") if p.is_file())
    log("")
    log(f"✓ النسخة المحمولة جاهزة (استُبدلت النسخة السابقة): {out_dir}")
    log(f"  الحجم: {total / (1024 * 1024):.1f} م.ب (بلا تثبيت، لا يستهلك مساحة أخرى)")
    log(f"  ffmpeg: {'مضمّن في resources/ffmpeg.exe' if has_ffmpeg else 'غير موجود — ميزات الرسم/التصدير تحتاجه'}")
    log(f"  شغّل: {out_dir / 'VideoForge.exe'}")
    log("  مهم: ابقَ مجلد ui/ بجانب الـ exe — التطبيق يقرأ الواجهة من القرص.")


def main() -> int:
    parser = argparse.ArgumentParser(description="بناء نسخة VideoForge المحمولة عبر GitHub Actions")
    parser.add_argument("-m", "--message", default="", help="رسالة commit للتغييرات غير المدفوعة")
    parser.add_argument("--force", action="store_true", help="أعد البناء حتى لو لا توجد تغييرات")
    parser.add_argument("--ui-only", action="store_true", help="حدّث ui/ فقط بلا CI (لا حاجة لإعادة بناء Rust)")
    parser.add_argument("--out", default=str(DEFAULT_OUT), help="مجلد الإخراج")
    args = parser.parse_args()

    out_dir = Path(args.out).resolve()
    state = load_state()

    log("VideoForge — بناء نسخة محمولة")
    log("(البناء على GitHub Actions، لا شيء يُبنى على جهازك)\n")

    changed = changed_files(state.get("sha"))
    problems = folder_problems(out_dir)
    exe_ready = (out_dir / "VideoForge.exe").is_file() and pe_machine(out_dir / "VideoForge.exe") == PE_MACHINE_X64

    if args.ui_only:
        if not exe_ready:
            log("• لا توجد نسخة سليمة بعد — أبني نسخة كاملة بدل تحديث ui/ وحدها.")
        else:
            log("• تحديث ui/ فقط (بلا إعادة بناء)…")
            copy_ui(out_dir)
            remaining = folder_problems(out_dir)
            if remaining:
                fail("النسخة غير سليمة بعد تحديث ui/: " + "، ".join(remaining))
            log(f"✓ حُدِّثت الواجهة في {out_dir} (نفس الـ exe).")
            return 0

    if not changed and not args.force:
        if exe_ready and not problems:
            log("✓ لا توجد تعديلات جديدة، والنسخة الموجودة سليمة — لا شيء لفعله.")
            log(f"  شغّل: {out_dir / 'VideoForge.exe'}")
            return 0
        if problems:
            log("• النسخة الموجودة ناقصة أو خاطئة:")
            for problem in problems:
                log(f"    - {problem}")
            log("  أعيد بناءها في نفس المكان…")

    if changed and only_ui(changed) and exe_ready and not problems and not args.force:
        log("• التعديلات في ui/ فقط — أحدّث الواجهة بدون إعادة بناء Rust.")
        copy_ui(out_dir)
        remaining = folder_problems(out_dir)
        if remaining:
            fail("النسخة غير سليمة بعد تحديث ui/: " + "، ".join(remaining))
        log(f"✓ حُدِّثت الواجهة في {out_dir} (نفس الـ exe).")
        return 0

    if changed:
        log(f"• الملفات المتغيّرة: {len(changed)}")
        for path in changed[:10]:
            log(f"    - {path}")
        if len(changed) > 10:
            log(f"    … و{len(changed) - 10} غيرها")

    message = args.message or "build: تحديث نسخة محمولة"
    commit_and_push(message)
    sha = git_sha()

    token = gh_token()
    run_id = find_run(token, sha, trigger=True)
    wait_run(token, run_id)
    temp_artifact = download_artifact(token, run_id)
    assemble(temp_artifact, out_dir)
    shutil.rmtree(temp_artifact, ignore_errors=True)
    save_state(sha)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except SystemExit as exit_code:
        # لو شغّلت الملف بالنقر المزدوج: لا تغلق النافذة قبل قراءة الخطأ.
        code = exit_code.code if isinstance(exit_code.code, int) else 0
        if code != 0 and sys.stdin is not None and sys.stdin.isatty():
            try:
                input("\nاضغط Enter للإغلاق…")
            except (EOFError, KeyboardInterrupt):
                pass
        raise
