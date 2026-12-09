#!/usr/bin/env bash
set -euo pipefail

host=https://downloads.lustre.software

repositories=(
  "netlinker-rocky-9 rpm"
  "netlinker-rocky-10 rpm"
  "netlinker-ubuntu-24 deb noble"
  "netlinker-ubuntu-26 deb resolute"
  "netlinker-debian-13 deb trixie"
)

directory=$1

response=$(mktemp)

trap 'rm -f "$response"' EXIT

# The identity token of the job lives five minutes, so each request asks for a new one.
identity() {
  curl --silent --show-error --fail --get --data-urlencode "audience=$host" --header @- \
    "$ACTIONS_ID_TOKEN_REQUEST_URL" <<< "Authorization: Bearer $ACTIONS_ID_TOKEN_REQUEST_TOKEN" |
    jq --exit-status --raw-output .value
}

request() {
  local url=$1 token

  shift

  token=$(identity) || return

  # The header comes on stdin, so the token is not in the argument list of the process.
  curl --silent --show-error --output "$response" --write-out '%{http_code}' \
    --header @- "$@" "$url" <<< "Authorization: Bearer $token"
}

stored_sha256() {
  local url=$1 token

  token=$(identity)

  curl --silent --show-error --fail --head --header @- "$url" <<< "Authorization: Bearer $token" |
    tr -d '\r"' | awk 'tolower($1) == "etag:" { print $2 }'
}

upload() {
  local url=$1 file=$2

  if [[ ${DRY_RUN:-} == 1 ]]; then
    echo "PUT $url ${file##*/}"

    return
  fi

  local attempt status stored

  for attempt in 1 2 3; do
    status=$(request "$url" --upload-file "$file") || status=000

    case $status in
      2??)
        return
        ;;
      409)
        stored=$(stored_sha256 "$url")

        if [[ $stored == "$(sha256sum "$file" | cut -d ' ' -f 1)" ]]; then
          return
        fi

        echo "::error::${file##*/} is already at $url with a different sha256" >&2

        exit 1
        ;;
      000 | 408 | 429 | 5??)
        sleep $((attempt * 5))
        ;;
      *)
        break
        ;;
    esac
  done

  echo "::error::PUT $url gave $status: $(cat "$response")" >&2

  exit 1
}

shopt -s nullglob

for repository in "${repositories[@]}"; do
  read -r name format suite <<< "$repository"

  files=("$directory"/*."$format")

  if ((${#files[@]} == 0)); then
    echo "::error::no .$format file in $directory" >&2

    exit 1
  fi

  for file in "${files[@]}"; do
    case $format in
      rpm)
        upload "$host/rpm/$name/${file##*/}" "$file"
        ;;
      deb)
        upload "$host/deb/$name/${file##*/}?distribution=$suite&component=main" "$file"
        ;;
    esac
  done
done
