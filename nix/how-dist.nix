# The "How it works" page (web/how/) as a servable directory: plain files, no
# wasm, so a plain copy and a handful of rewrites.
#
# The source shell names its stylesheet, theme script and badges by their
# places in the source tree (`../src/theme.css`, `../../web-rs/prefs/theme.js`,
# `/0rwx/`), so a static server over this tree's root shows it as is. This build
# copies those files in beside the page and points the shell at them under
# `base`:
#
# - the hosted site passes `/about/how/`: relayd answers `/about/how` (no
#   trailing slash) with the directory's index.html, against which a relative
#   `styles.css` would resolve to `/about/styles.css`. The scripts' own
#   `./x.js` imports resolve against the script's URL, so only the shell's
#   references need the prefix.
#
# `tier` is the walk the page opens on (`data-default-tier`): each site
# defaults to its own.
#
# Output: index.html, the page's modules and styles.css, theme.css with the
# brand/ directory beside it (it loads the wordmark font from there),
# theme.js, and 0rwx/ (the footer's badges). Every rewrite is checked, and no
# source-tree path, inline script or inline style may survive.
{
  lib,
  runCommand,
  src,
  base,
  tier,
}:

assert lib.assertMsg (lib.elem tier [
  "hosted"
  "free"
]) "how-dist: tier is hosted or free, not ${tier}";

runCommand "sounding-how-dist-${tier}" { } ''
  how=${src}/web/how
  prefs=${src}/web-rs/prefs
  mkdir -p $out
  cp $how/*.js $how/styles.css $out/
  cp ${src}/web/src/theme.css $out/theme.css
  cp -r $prefs/brand $out/brand
  cp $prefs/theme.js $out/theme.js
  cp -r $prefs/0rwx $out/0rwx
  test -f $out/brand/SpaceGrotesk-thesounding.woff2
  test -f $out/0rwx/AI-X-light.svg -a -f $out/0rwx/AI-X-dark.svg
  test -f $out/copy.en.js

  # Each rewrite must find its target: a renamed source path fails the
  # build rather than shipping a page that 404s its own stylesheet. The
  # needles are basic regexes, and the source-tree ones spell their dots
  # `\.`: written plain, `../` inside a string reads as a nix path to the
  # operator repository's test that this tree never reaches outside itself.
  for needle in \
    'href="\.\./src/theme\.css"' \
    'href="styles.css"' \
    'src="\.\./\.\./web-rs/prefs/theme\.js"' \
    'src="/0rwx/AI-X-light.svg"' \
    'src="/0rwx/AI-X-dark.svg"' \
    'src="how.js"' \
    'data-default-tier="hosted"'; do
    grep -q "$needle" $how/index.html || {
      echo "web/how/index.html no longer says $needle" >&2
      exit 1
    }
  done
  sed -e 's|href="\.\./src/theme\.css"|href="${base}theme.css"|' \
      -e 's|href="styles.css"|href="${base}styles.css"|' \
      -e 's|src="\.\./\.\./web-rs/prefs/theme\.js"|src="${base}theme.js"|' \
      -e 's|src="/0rwx/|src="${base}0rwx/|g' \
      -e 's|src="how.js"|src="${base}how.js"|' \
      -e 's|data-default-tier="hosted"|data-default-tier="${tier}"|' \
      $how/index.html > $out/index.html

  grep -qF 'data-default-tier="${tier}"' $out/index.html
  if grep -qE '(href|src)="\.\./' $out/index.html \
    || grep -qE '(href|src)="/0rwx/' $out/index.html; then
    echo "how-dist: a source-tree path survived in index.html" >&2
    exit 1
  fi
  inline="$(grep -o '<script[^>]*>' $out/index.html | grep -v ' src="' || true)"
  if [ -n "$inline" ] || grep -q '<style' $out/index.html; then
    echo "how-dist: index.html carries an inline script or style" >&2
    exit 1
  fi
''
