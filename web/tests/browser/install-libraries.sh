#!/usr/bin/env bash
# Installs what the browser of the page's tests needs from Ubuntu. It asks for sudo, so nothing runs it by itself. When everything is
# there, it does nothing, and it is safe to run again.
#
#     install-libraries.sh                  Installs what is missing
#     install-libraries.sh --simulate       Says what it would install, without sudo
#     install-libraries.sh --into <folder>  Unpacks everything into that folder, without sudo and with no change to the computer.
#                                           Then set OPSFLOOR_BROWSER_LIBRARIES to it when you run the tests
#
# It is a shell script, and no TypeScript, since all that it does is to call apt.
set -euo pipefail

packages=(
	fontconfig
	fonts-liberation
	libasound2t64
	libatk1.0-0t64
	libatspi2.0-0t64
	libgbm1
	libnspr4
	libnss3
	libx11-6
	libxcb1
	libxcomposite1
	libxdamage1
	libxext6
	libxfixes3
	libxkbcommon0
	libxrandr2
)

is_installed() {
	local state
	state=$(dpkg-query --show --showformat='${db:Status-Status}' "$1" 2>/dev/null) || return 1
	[[ "${state}" == installed ]]
}

unpack_into() {
	local folder machine plan package
	local -a all
	mkdir -p "$1/packages" "$1/root"
	folder=$(realpath "$1")
	machine=$(uname -m)
	# What is installed already is not in the plan, and the browser finds that by itself.
	plan=$(apt-get install --simulate --no-install-recommends "${packages[@]}" | awk '/^Inst /{print $2}')
	if [[ -z "${plan}" ]]; then
		echo "Every package is there, so there is nothing to unpack."
		return
	fi
	mapfile -t all <<<"${plan}"
	# apt-get checks the signatures here as it does when it installs. It downloads into the folder that it is started in.
	(cd "${folder}/packages" && apt-get download "${all[@]}")
	for package in "${folder}"/packages/*.deb; do
		dpkg-deb --extract "${package}" "${folder}/root"
	done
	ln -sfn "root/usr/lib/${machine}-linux-gnu" "${folder}/lib"
	cat >"${folder}/fonts.conf" <<END
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>${folder}/root/usr/share/fonts</dir>
  <cachedir>${folder}/font-cache</cachedir>
  <match target="pattern">
    <edit name="family" mode="append_last"><string>Liberation Sans</string></edit>
  </match>
</fontconfig>
END
	printf 'Unpacked %s packages. Run the tests with OPSFLOOR_BROWSER_LIBRARIES=%s\n' "${#all[@]}" "${folder}"
}

if [[ "${1:-}" == --into ]]; then
	unpack_into "${2:?Name a folder}"
	exit
fi

missing=()
for package in "${packages[@]}"; do
	# shellcheck disable=SC2310 # It answers a question, and "no" is no failure.
	is_installed "${package}" || missing+=("${package}")
done
if ((${#missing[@]} == 0)); then
	echo "Every package is there."
elif [[ "${1:-}" == --simulate ]]; then
	apt-get install --simulate --no-install-recommends "${missing[@]}"
else
	sudo apt-get update
	sudo apt-get install --yes --no-install-recommends "${missing[@]}"
fi
