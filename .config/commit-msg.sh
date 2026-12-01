#!/bin/sh
# Rejects a commit message that is not one line of `type(scope): description`. Merge and revert messages pass

message=$(sed -e '/^# -* >8 -*$/,$d' -e '/^#/d' "$1" | sed -e :a -e '/^\n*$/{$d;N;ba' -e '}')
first=$(printf '%s\n' "$message" | head -n 1)

case "$first" in
Merge\ * | Revert\ \"*) exit 0 ;;
esac

pattern='^(feat|fix|refactor|docs|test|chore|perf|style)\((typescript|python|rust|cli|go|repo)\): [a-z0-9`].*[^. ]$'

if [ "$(printf '%s\n' "$message" | wc -l)" -ne 1 ] || ! printf '%s\n' "$first" | grep -Eq "$pattern"; then
	echo "commit-msg: expected one line of 'type(scope): description'" >&2
	echo "  types: feat fix refactor docs test chore perf style" >&2
	echo "  scope: typescript python rust cli go, or repo for the root" >&2
	echo "  description: starts lowercase, no trailing period, no body" >&2
	exit 1
fi
