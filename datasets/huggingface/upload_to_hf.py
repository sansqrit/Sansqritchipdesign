"""Upload the questions and answers, the example designs and their reference documents to a Hugging Face dataset.

    pip install huggingface_hub
    hf auth login
    python datasets/huggingface/upload_to_hf.py --repo sansqrit/sansqrit-chip-design

Add --dry-run to list the files without uploading.
"""
import argparse
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
DOCS = ["QUESTIONS.md", "SQC_FORMAT.md", "sqc.schema.json", "COMPONENTS.md", "PHYSICS.md"]


def questions():
    """The rows of qa.jsonl, read from docs/QUESTIONS.md: ## topic, ### question, answer, *Source: ...*"""
    text = (ROOT / "docs" / "QUESTIONS.md").read_text(encoding="utf-8")
    for part in re.split(r"^## ", text, flags=re.M)[1:]:
        topic, *entries = re.split(r"^### ", part, flags=re.M)
        for e in entries:
            m = re.fullmatch(r"(.+?)\n\n(.+)\n\n\*Source: (.+)\*\s*", e, flags=re.S)
            if not m:
                raise SystemExit(f"docs/QUESTIONS.md: no answer or source for: {e.splitlines()[0]}")
            yield {"topic": topic.strip(), "question": m[1], "answer": m[2], "source": m[3]}


def files():
    """Path in the dataset, and the file on disk or its content."""
    yield "README.md", HERE / "README.md"
    yield "qa.jsonl", "".join(json.dumps(q, ensure_ascii=False) + "\n" for q in questions()).encode()
    yield "LICENSE", ROOT / "LICENSE"
    yield "examples/README.md", ROOT / "examples" / "README.md"
    for p in sorted((ROOT / "examples").glob("*.sqc")):
        yield f"examples/{p.name}", p
    for n in DOCS:
        yield f"docs/{n}", ROOT / "docs" / n


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--repo", required=True, help="for example your-name/sansqrit-chip-design")
    a.add_argument("--private", action="store_true")
    a.add_argument("--dry-run", action="store_true")
    a = a.parse_args()
    todo = list(files())
    if a.dry_run:
        for name, p in todo:
            print(f"{len(p) if isinstance(p, bytes) else p.stat().st_size:>8}  {name}")
        return
    from huggingface_hub import CommitOperationAdd, HfApi
    api = HfApi()
    api.create_repo(a.repo, repo_type="dataset", private=a.private, exist_ok=True)
    api.create_commit(a.repo, [CommitOperationAdd(name, p if isinstance(p, bytes) else str(p)) for name, p in todo], repo_type="dataset",
                      commit_message="Sansqrit Chip designs and reference")
    print(f"Uploaded {len(todo)} files to https://huggingface.co/datasets/{a.repo}")


if __name__ == "__main__":
    main()
