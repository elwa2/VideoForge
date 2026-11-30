#!/usr/bin/env python3
"""
setup_signing.py - إعداد توقيع التحديث التلقائي لـ VideoForge ثم إطلاق النسخة.

الاستخدام (من جذر المستودع):
    python setup_signing.py            # يعد المفاتيح والأسرار فقط
    python setup_signing.py 0.1.0      # ويشغّل build-release.py 0.1.0 بعدها

الخطوات:
  1) يولّد زوج مفاتيح Tauri (cargo tauri signer generate)
  2) يرفع TAURI_SIGNING_PRIVATE_KEY و TAURI_SIGNING_PRIVATE_KEY_PASSWORD
     كأسرار في GitHub عبر gh (دون طباعتهما)
  3) يستبدل plugins.updater.pubkey في src-tauri/tauri.conf.json
  4) (اختياري) يشغّل python build-release.py <version>
"""
import getpass
import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
CONF = ROOT / "src-tauri" / "tauri.conf.json"
KEY = Path.home() / ".tauri" / "videoforge.key"
PUB = Path(str(KEY) + ".pub")


def die(msg):
    print(f"\n[خطأ] {msg}")
    sys.exit(1)


def run(cmd, **kw):
    return subprocess.run(cmd, cwd=ROOT, **kw)


def need(tool, hint):
    if shutil.which(tool) is None:
        die(f"الأداة '{tool}' غير موجودة. {hint}")


def ensure_tauri_cli():
    r = run(["cargo", "tauri", "--version"], capture_output=True, text=True)
    if r.returncode == 0:
        return
    ans = input("tauri-cli غير مثبت. أثبّته الآن (cargo install tauri-cli --version ^2)؟ [y/N] ")
    if ans.strip().lower() != "y":
        die("المطلوب tauri-cli لتوليد المفاتيح.")
    if run(["cargo", "install", "tauri-cli", "--version", "^2", "--locked"]).returncode != 0:
        die("فشل تثبيت tauri-cli.")


def get_password():
    while True:
        p1 = getpass.getpass("كلمة سر المفتاح الخاص (لن تُعرض): ")
        if not p1:
            print("لا يمكن أن تكون فارغة.")
            continue
        if p1 == getpass.getpass("أعدها للتأكيد: "):
            return p1
        print("غير متطابقتين، حاول مرة أخرى.")


def generate_key(password):
    KEY.parent.mkdir(parents=True, exist_ok=True)
    for p in (KEY, PUB):
        if p.exists():
            p.unlink()
    r = run(["cargo", "tauri", "signer", "generate", "--ci",
             "-w", str(KEY), "-p", password])
    if r.returncode != 0 or not KEY.exists() or not PUB.exists():
        die("فشل توليد المفاتيح.")
    print(f"تم توليد المفتاح: {KEY}")


def set_secret(name, value):
    r = run(["gh", "secret", "set", name], input=value, text=True)
    if r.returncode != 0:
        die(f"فشل رفع السر {name}. تأكد من gh auth login ومن أنك داخل المستودع الصحيح.")
    print(f"تم رفع السر: {name}")


def update_pubkey():
    if not CONF.exists():
        die(f"لم أجد {CONF}")
    shutil.copy2(CONF, CONF.with_suffix(".json.bak"))
    data = json.loads(CONF.read_text(encoding="utf-8"))
    pub = PUB.read_text(encoding="utf-8").strip()
    data.setdefault("plugins", {}).setdefault("updater", {})["pubkey"] = pub
    CONF.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print("تم تحديث plugins.updater.pubkey (نسخة احتياطية: tauri.conf.json.bak)")


def main():
    version = sys.argv[1] if len(sys.argv) > 1 else None

    need("cargo", "ثبّت Rust من rustup.rs")
    need("gh", "ثبّت GitHub CLI ثم نفّذ: gh auth login")
    if run(["gh", "auth", "status"], capture_output=True).returncode != 0:
        die("غير مسجّل في gh. نفّذ: gh auth login")
    ensure_tauri_cli()

    password = get_password()
    generate_key(password)

    set_secret("TAURI_SIGNING_PRIVATE_KEY", KEY.read_text(encoding="utf-8"))
    set_secret("TAURI_SIGNING_PRIVATE_KEY_PASSWORD", password)

    update_pubkey()

    print("\n--- مهم ---")
    print(f"احفظ نسخة من {KEY} وكلمة السر في مكان آمن (مدير كلمات سر).")
    print("لو ضاع المفتاح لن تستطيع إصدار تحديثات للمستخدمين الحاليين.")
    print("لا ترفع المفتاح إلى Git. ولا تنسَ عمل commit لتغيير tauri.conf.json.\n")

    if version:
        if input(f"أشغّل build-release.py {version} الآن؟ [y/N] ").strip().lower() == "y":
            script = ROOT / "build-release.py"
            if not script.exists():
                die("build-release.py غير موجود.")
            sys.exit(run([sys.executable, str(script), version]).returncode)
    else:
        print("للإطلاق لاحقاً: python build-release.py 0.1.0")


if __name__ == "__main__":
    main()
