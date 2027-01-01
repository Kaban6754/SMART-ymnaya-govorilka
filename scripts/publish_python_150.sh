#!/usr/bin/env bash
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "${GITHUB_REPOSITORY:-}" == Kaban6754/SMART-ymnaya-govorilka && "${GITHUB_REF:-}" == refs/heads/release/python-1.5.0 ]]
run=53079509897
target=6c7d6cf96854a40e5cd1113542a344bd0e96a69d
artifact=18377406482
tag=python-1.5.0
api="repos/$GITHUB_REPOSITORY"
gh api "$api/actions/runs/$run" | jq -e --arg sha "$target" '.head_sha==$sha and .status=="completed" and .conclusion=="success" and .head_branch=="feature/python-1.5.0-parity"'
gh api "$api/actions/runs/$run/jobs?per_page=100" | jq -e '(.jobs | length)==3 and (.jobs|all(.conclusion=="success")) and (.jobs|map(.name)|sort)==["live-windows (windows-2022)","live-windows (windows-2025)","package"]'
gh api "$api/actions/artifacts/$artifact" | jq -e --arg sha "$target" --argjson run "$run" '.name=="python-1.5.0-candidate" and (.expired==false) and .workflow_run.id==$run and .workflow_run.head_sha==$sha and .digest=="sha256:a20eda3aeebddf05f9277232e2cfbdb86db4eda3c7f8e12f8fbaf71478a52250"'
mkdir release-bundle
gh run download "$run" --repo "$GITHUB_REPOSITORY" --name python-1.5.0-candidate --dir release-bundle
cd release-bundle
files=(SMART-Python-1.5.0-portable-win-x64.zip SMART-Python-1.5.0-setup-win-x64.exe SHA256SUMS.txt)
[[ $(find . -maxdepth 1 -type f | wc -l) == 3 && $(wc -l < SHA256SUMS.txt) == 2 ]]
sha256sum --strict -c SHA256SUMS.txt
printf '%s\n' 'ac3ebc12479d25083dc6866962a153e2643d82a5ea81e2de4b1c4ef394a4c4d4  SMART-Python-1.5.0-portable-win-x64.zip' '38737ea485374acaece8012a045b6ad8ed195495c6ab80599022cadd996a76ec  SMART-Python-1.5.0-setup-win-x64.exe' | sha256sum --strict -c -
unzip -tq "${files[0]}"
if gh release view "$tag" --repo "$GITHUB_REPOSITORY" >/dev/null 2>&1; then echo 'Release exists; refusing overwrite.'; exit 1; fi
if git ls-remote --exit-code origin "refs/tags/$tag" >/dev/null 2>&1; then echo 'Tag exists; refusing overwrite.'; exit 1; fi
gh release create "$tag" --repo "$GITHUB_REPOSITORY" --target "$target" --draft --title "SMART 1.5.0 — Python Edition" --notes-file ../PYTHON-1.5.0-RELEASE.md "${files[@]}"
draft=$(gh api "$api/releases?per_page=100" | jq -e --arg tag "$tag" '[.[] | select(.tag_name==$tag and .draft)] | if length==1 then .[0] else error("Expected one exact draft") end')
[[ $(jq -r '.target_commitish' <<<"$draft") == "$target" && $(jq '.assets | length' <<<"$draft") == 3 ]]
for f in "${files[@]}"; do
  sha=$(sha256sum "$f" | cut -d' ' -f1)
  size=$(stat -c%s "$f")
  jq -e --arg n "$f" --arg digest "sha256:$sha" --argjson size "$size" '.assets | any(.name==$n and .digest==$digest and .size==$size and .state=="uploaded")' <<<"$draft" >/dev/null
done
# This is a separate release. Keep all existing releases and the Latest alias unchanged.
gh release edit "$tag" --repo "$GITHUB_REPOSITORY" --draft=false --prerelease=false --latest=false
public=$(gh api "$api/releases/tags/$tag")
jq -e --arg tag "$tag" '.draft==false and .prerelease==false and .tag_name==$tag and (.assets | length)==3' <<<"$public"
echo "Published $(jq -r .html_url <<<"$public")"
