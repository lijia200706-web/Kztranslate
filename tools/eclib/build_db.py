#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""ECCEDICT(ecdict.csv) -> SQLite（按参考项目逻辑：一拼写一条，释义保留原文多行、每行行首词性）。

输出：<project>/assets/dict/{minedict.db, manifest.json, build_report.json}
用法：python tools/eclib/build_db.py [--source <dir>] [--out <dir>]
"""
import argparse, csv, hashlib, json, os, re, sqlite3, sys, time, unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
PROJECT = os.path.dirname(os.path.dirname(HERE))
DEFAULT_SRC = os.path.join(PROJECT, "..", "_ecc_src")
DEFAULT_OUT = os.path.join(PROJECT, "assets", "dict")

APOS = {"\u2019", "\u2018", "\u02bc", "`"}
FULL2HALF = {"，": ",", "；": ";", "：": ":", "！": "!", "？": "?", "、": ",", "（": "(", "）": ")",
             "。": ".", "“": '"', "”": '"', "‘": "'", "’": "'", "《": "<", "》": ">"}
TRAIL = ",.;:!?，。；：！？、 "

def norm_key(s):
    if not s: return ""
    s = unicodedata.normalize("NFKC", s)
    s = "".join("'" if ch in APOS else ch for ch in s).strip().lower()
    return re.sub(r"\s+", " ", s)

def sense_norm(s):
    if not s: return ""
    s = unicodedata.normalize("NFKC", s)
    s = "".join(FULL2HALF.get(ch, ch) for ch in s)
    s = re.sub(r"\s+", " ", s).strip()
    return s.strip(TRAIL)

def han_count(s):
    return sum(1 for ch in s if "\u4e00" <= ch <= "\u9fff")

POS_PREFIX_RE = re.compile(r"^(\[[^\]]{1,16}\]|[a-zA-Z]{1,8}\.)\s*")
BRACKET_RE = re.compile(r"[（(\[][^）)\]]*[）)\]]")

def split_units(text):
    text = BRACKET_RE.sub("", text)
    return [p.strip() for p in re.split(r"[;；,，、]", text) if p.strip()]

def rank_of(frq, bnc):
    vals = []
    for v in (frq, bnc):
        try:
            n = int(v)
            if n > 0: vals.append(n)
        except (ValueError, TypeError):
            pass
    return min(vals) if vals else 2_000_000

SCHEMA = """
PRAGMA page_size=8192;
PRAGMA encoding='UTF-8';
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT) WITHOUT ROWID;
CREATE TABLE entries(
  norm_key TEXT PRIMARY KEY NOT NULL,
  headword TEXT NOT NULL,
  phonetic TEXT,
  translation TEXT,
  sort_rank INTEGER,
  exchange TEXT
) WITHOUT ROWID;
CREATE TABLE senses_index(
  sense_norm TEXT NOT NULL,
  norm_key TEXT NOT NULL,
  PRIMARY KEY(sense_norm, norm_key)
) WITHOUT ROWID;
CREATE TABLE inflections(
  form_norm TEXT NOT NULL,
  norm_key TEXT NOT NULL,
  form_type TEXT NOT NULL,
  PRIMARY KEY(form_norm, norm_key, form_type)
) WITHOUT ROWID;
CREATE TABLE headword_variants(
  norm_key TEXT NOT NULL, headword TEXT NOT NULL, sort_rank INTEGER,
  PRIMARY KEY(norm_key, headword)
) WITHOUT ROWID;
"""

def build(src_dir, out_dir):
    t0 = time.time()
    csv_path = os.path.join(src_dir, "ecdict.csv")
    if not os.path.exists(csv_path):
        print("缺少源文件：", csv_path, file=sys.stderr); sys.exit(2)
    os.makedirs(out_dir, exist_ok=True)
    db_path = os.path.join(out_dir, "minedict.db")
    if os.path.exists(db_path): os.remove(db_path)
    conn = sqlite3.connect(db_path)
    conn.executescript(SCHEMA)
    cur = conn.cursor(); cur.execute("BEGIN")

    seen = set(); rows = 0; anomalies = 0; sense_rows = 0; infl_rows = 0
    with open(csv_path, encoding="utf-8", newline="") as f:
        for row in csv.DictReader(f):
            rows += 1
            try:
                word = (row.get("word") or "").strip()
                if not word or len(word) > 128: continue
                translation = (row.get("translation") or "")
                translation = translation.replace("\\r\\n", "\n").replace("\\n", "\n").replace("\r\n", "\n").strip()
                if not translation: continue
                nk = norm_key(word)
                if not nk: continue
                rank = rank_of(row.get("frq"), row.get("bnc"))
                if nk in seen:
                    old = cur.execute("SELECT sort_rank FROM entries WHERE norm_key=?", (nk,)).fetchone()
                    old_rank = old[0] if old and old[0] is not None else 2_000_000
                    cur.execute("INSERT OR IGNORE INTO headword_variants(norm_key,headword,sort_rank) VALUES(?,?,?)", (nk, word, rank))
                    if rank < old_rank:
                        cur.execute("UPDATE entries SET headword=?,sort_rank=? WHERE norm_key=?", (word, rank, nk))
                    continue
                phonetic = (row.get("phonetic") or "").strip() or None
                exchange = (row.get("exchange") or "").strip() or None
                cur.execute("INSERT INTO entries(norm_key,headword,phonetic,translation,sort_rank,exchange) VALUES(?,?,?,?,?,?)",
                            (nk, word, phonetic, translation, rank, exchange))
                seen.add(nk)
                # 意思单元反查（含单字，汉字>=1）
                sn_seen = set()
                for line in translation.split("\n"):
                    line = line.strip()
                    if not line: continue
                    m = POS_PREFIX_RE.match(line)
                    rest = line[m.end():] if m else line
                    for u in split_units(rest):
                        sn = sense_norm(u)
                        if han_count(sn) >= 1 and len(sn) <= 24 and sn not in sn_seen:
                            sn_seen.add(sn)
                            cur.execute("INSERT OR IGNORE INTO senses_index(sense_norm,norm_key) VALUES(?,?)", (sn, nk))
                            sense_rows += 1
                # 词形
                if exchange:
                    for tk in exchange.split("/"):
                        if ":" not in tk: continue
                        t, _, form = tk.partition(":")
                        form = form.strip()
                        if not form: continue
                        fn = norm_key(form)
                        if fn and fn != nk:
                            cur.execute("INSERT OR IGNORE INTO inflections(form_norm,norm_key,form_type) VALUES(?,?,?)", (fn, nk, t.strip()))
                            infl_rows += 1
            except Exception:
                anomalies += 1; continue

    conn.commit()
    cur.execute("ANALYZE"); conn.commit()
    cur.execute("VACUUM"); conn.commit()

    entry_count = cur.execute("SELECT COUNT(*) FROM entries").fetchone()[0]
    sense_count = cur.execute("SELECT COUNT(*) FROM senses_index").fetchone()[0]
    infl_count = cur.execute("SELECT COUNT(*) FROM inflections").fetchone()[0]
    cur.execute("PRAGMA user_version=2")
    meta = {"schema_version": "2", "data_version": "ECCEDICT/ecdict.csv",
            "entries": entry_count, "senses_index": sense_count, "inflections": infl_count,
            "single_phonetic": "1", "build_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}
    cur.executemany("INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)", [(k, str(v)) for k, v in meta.items()])
    conn.commit()

    db_bytes = os.path.getsize(db_path)
    db_sha = hashlib.sha256(open(db_path, "rb").read()).hexdigest()
    manifest = {"schema_version": 2, "data_version": meta["data_version"], "build_time": meta["build_time"],
                "db_sha256": db_sha, "bytes": db_bytes, "entry_count": entry_count,
                "sense_count": sense_count, "single_phonetic": True}
    json.dump(manifest, open(os.path.join(out_dir, "manifest.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=2)
    report = {"source": "github.com/pangdahua/ECCEDICT ecdict.csv", "csv_rows": rows, "anomalies": anomalies,
              "entries": entry_count, "senses_index": sense_count, "inflections": infl_count,
              "db_bytes": db_bytes, "db_sha256": db_sha, "elapsed_sec": round(time.time() - t0, 1)}
    json.dump(report, open(os.path.join(out_dir, "build_report.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=2)

    r = cur.execute("SELECT phonetic,translation FROM entries WHERE norm_key='light'").fetchone()
    print("自检 light phonetic=", r[0] if r else None)
    print("自检 light translation=", repr(r[1][:120]) if r else None)
    conn.close()
    print(f"完成: entries={entry_count}, senses_index={sense_count}, inflections={infl_count}, db={db_bytes/1048576:.1f}MB, 耗时{time.time()-t0:.1f}s")

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--source", default=DEFAULT_SRC)
    ap.add_argument("--out", default=DEFAULT_OUT)
    ns = ap.parse_args()
    build(ns.source, ns.out)

if __name__ == "__main__":
    main()