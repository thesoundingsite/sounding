# The round trip for a drafted catalog: the catalog flattened by the copy
# crate's emitter, translated back to English by a machine that is not the one
# that drafted it, and laid beside the draft in `<sheets>/<tag>.md` —
# `web-rs/copy/review`, beside the catalog it reviews, unless
# BACKTRANSLATE_SHEET_DIR says where; a gitignored directory, the sheet being
# regenerable output, not a document (docs/README.md). A reading aid for someone
# who reads only English — run by hand when a catalog changes, never by the
# gate: a translator's output is not a pass/fail oracle.
#
# Spanish, French, and German go through Bergamot (translateLocally with
# nixpkgs' X-en models: tiny for es and fr, base for de); Hebrew,
# Portuguese, Chinese, Russian, and Arabic through Argos Translate, whose
# X→en models the script fetches into $HOME/.local/share/argos-translate on
# first use — Bergamot publishes no model for those five, and Argos's
# Spanish one degenerates into repeated tokens (all measured). Runs inside
# the dev shell: cargo comes from there.
{
  symlinkJoin,
  writeShellApplication,
  translatelocally,
  translatelocally-models,
  python3,
}:
let
  # One share tree with every Bergamot model the script may pick.
  bergamotModels = symlinkJoin {
    name = "bergamot-models";
    paths = with translatelocally-models; [
      es-en-tiny
      fr-en-tiny
      de-en-base
    ];
  };
in
writeShellApplication {
  name = "backtranslate-catalog";
  runtimeInputs = [
    translatelocally
    (python3.withPackages (p: [ p.argostranslate ]))
  ];
  text = ''
    tag="''${1:?usage: backtranslate-catalog <ar|de|es|fr|he|pt|ru|zh>   (inside the dev shell, from the source tree)}"
    # The source tree is the directory holding the frontend workspace, found
    # from wherever this runs beneath it: a store script cannot know where a
    # checkout is, and the git toplevel is not this tree when it sits inside
    # a larger checkout.
    until [ -f web-rs/Cargo.toml ]; do
      if [ "$PWD" = / ]; then
        echo "backtranslate-catalog: run it from inside the source tree (the one holding web-rs/Cargo.toml)" >&2
        exit 1
      fi
      cd ..
    done
    sheets="''${BACKTRANSLATE_SHEET_DIR:-web-rs/copy/review}"
    emit() {
      cargo run --locked --quiet --manifest-path web-rs/Cargo.toml -p sounding-web-copy --bin emit -- "$@"
    }
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    emit plain "$tag" > "$work/plain.tsv"
    cut -f3 "$work/plain.tsv" > "$work/text.txt"
    case "$tag" in
      es | fr | de)
        case "$tag" in
          de) model="de-en-base" ;;
          *) model="$tag-en-tiny" ;;
        esac
        engine="Bergamot (translateLocally $model)"
        export XDG_DATA_DIRS="${bergamotModels}/share''${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
        LC_ALL=C.UTF-8 translateLocally -m "$model" < "$work/text.txt" > "$work/back.txt"
        ;;
      he | pt | zh | ru | ar)
        engine="Argos Translate ($tag→en)"
        python3 - "$work/text.txt" "$tag" > "$work/back.txt" <<'PY'
    import sys
    import argostranslate.package as packages
    import argostranslate.translate as translate
    tag = sys.argv[2]
    if not any(p.from_code == tag and p.to_code == "en" for p in packages.get_installed_packages()):
        packages.update_package_index()
        wanted = next(p for p in packages.get_available_packages() if p.from_code == tag and p.to_code == "en")
        packages.install_from_path(wanted.download())
    for line in open(sys.argv[1], encoding="utf-8"):
        print(translate.translate(line.rstrip("\n"), tag, "en").replace("\n", " "))
    PY
        ;;
      *)
        echo "backtranslate-catalog: no translator wired for $tag (ar, de, es, fr, he, pt, ru, zh)" >&2
        exit 1
        ;;
    esac
    if [ "$(wc -l < "$work/text.txt")" != "$(wc -l < "$work/back.txt")" ]; then
      echo "backtranslate-catalog: the translator returned a different number of lines" >&2
      exit 1
    fi
    {
      echo "# $engine, $(date -I)"
      paste <(cut -f1,2 "$work/plain.tsv") "$work/back.txt"
    } > "$work/back.tsv"
    mkdir -p "$sheets"
    emit review "$tag" "$work/back.tsv" > "$sheets/$tag.md"
    echo "$sheets/$tag.md   (round trip by $engine)"
  '';
}
