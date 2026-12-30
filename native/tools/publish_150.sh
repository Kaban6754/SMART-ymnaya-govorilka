#!/usr/bin/env bash
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "${GITHUB_REPOSITORY:-}" == Kaban6754/SMART-ymnaya-govorilka && "${GITHUB_REF:-}" == refs/heads/release/1.5.0 ]]
tag=rust-1.5.0
files=(SMART-1.5.0.0-rust-win-x64.zip SMART-1.5.0.0-rust-setup-win-x64.exe SMART-1.5.0.0-rust-SHA256SUMS.txt)
cd release-bundle
[[ $(wc -l < "${files[2]}") -eq 2 ]]
sha256sum --strict -c "${files[2]}"
for f in "${files[@]}"; do test -s "$f"; done
# Refuse to replace an existing release or tag. No old release changes.
if gh release view "$tag" --repo "$GITHUB_REPOSITORY" >/dev/null 2>&1; then echo 'Release already exists; refusing overwrite.'; exit 1; fi
if git ls-remote --exit-code origin "refs/tags/$tag" >/dev/null 2>&1; then echo 'Tag already exists; refusing overwrite.'; exit 1; fi
gh release create "$tag" --repo "$GITHUB_REPOSITORY" --target "$GITHUB_SHA" --draft --title "SMART 1.5.0 — Rust" --notes-file ../native/RELEASE-1.5.0.md "${files[@]}"
# Verify all three actual uploads in this draft before making it public.
draft=$(gh api "repos/$GITHUB_REPOSITORY/releases?per_page=100" | jq -e --arg tag "$tag" '[.[] | select(.tag_name==$tag and .draft)] | if length==1 then .[0] else error("Expected one exact draft") end')
[[ $(jq -r '.draft' <<<"$draft") == true ]]
[[ $(jq -r '.target_commitish' <<<"$draft") == "$GITHUB_SHA" ]]
[[ $(jq '.assets | length' <<<"$draft") -eq 3 ]]
for f in "${files[@]}"; do
  sha=$(sha256sum "$f" | cut -d' ' -f1)
  size=$(stat -c%s "$f")
  jq -e --arg n "$f" --arg digest "sha256:$sha" --argjson size "$size" '.assets | any(.name==$n and .digest==$digest and .size==$size and .state=="uploaded")' <<<"$draft" >/dev/null
done
# Keep the legacy Python release as GitHub's "latest" alias so its updater never
# silently attempts a cross-edition install. README and site link directly to 1.5.
gh release edit "$tag" --repo "$GITHUB_REPOSITORY" --draft=false --prerelease=false --latest=false
public=$(gh api "repos/$GITHUB_REPOSITORY/releases/tags/$tag")
jq -e --arg t "$tag" '.draft==false and .prerelease==false and .tag_name==$t and (.assets | length)==3' <<<"$public" >/dev/null
echo "Published $(jq -r .html_url <<<"$public")"
