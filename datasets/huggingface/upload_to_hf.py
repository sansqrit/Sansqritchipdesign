"""Upload the example designs and their reference documents to a Hugging Face dataset.

    pip install huggingface_hub
    hf auth login
    python datasets/huggingface/upload_to_hf.py --repo sansqrit/sansqrit-chip-design

Add --dry-run to list the files without uploading.
"""
import argparse
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
DOCS = ["SQC_FORMAT.md", "sqc.schema.json", "COMPONENTS.md", "PHYSICS.md"]


def files():
    """Path in the dataset and file on disk."""
    yield "README.md", HERE / "README.md"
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
            print(f"{p.stat().st_size:>8}  {name}")
        return
    from huggingface_hub import CommitOperationAdd, HfApi
    api = HfApi()
    api.create_repo(a.repo, repo_type="dataset", private=a.private, exist_ok=True)
    api.create_commit(a.repo, [CommitOperationAdd(name, str(p)) for name, p in todo], repo_type="dataset",
                      commit_message="Sansqrit Chip designs and reference")
    print(f"Uploaded {len(todo)} files to https://huggingface.co/datasets/{a.repo}")


if __name__ == "__main__":
    main()
