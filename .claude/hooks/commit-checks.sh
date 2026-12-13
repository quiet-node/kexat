#!/usr/bin/env bash
# PreToolUse hook for Bash, layer 2 of ADR 0047 (local gates). Before a `git commit` runs, it checks what that commit will store and blocks it with exit 2 when a check fails:
#   (a) the commit signs off with -s and keeps cryptographic signing on (AGENTS.md section 3 rule 6, PD-55, PD-97 (c));
#   (b) the message is one title line, optionally followed by Signed-off-by trailers, with no attribution footer, and the author is no attribution either (rule 6);
#   (c) no em dash in the message or in any staged text blob (rule 7);
#   (d) no private key or access token material in the message or in any staged blob (rule 4);
#   (e) when the stored tree has a root Cargo.toml, `cargo fmt --all --check` and `cargo check --workspace --all-targets --locked` pass on that tree.
# It reads copies only: of the index, of the object store (a temporary store that reads the real one as an alternate), the raw staged blobs, a checked-out tree for cargo, and a temporary cargo target folder, so the repository is left as it was.
# It fails closed: a commit it cannot place, a message or blob it cannot read, a hook mechanism the repository sets up that could run inside the commit, and any failure of its own block with exit 2. The hook mechanisms checked are exactly these: an executable file other than *.sample in a hooks folder the repository controls (its own hooks folder, or a core.hooksPath set in repository or worktree configuration, an included file or the environment); a hook.<name>.command set at repository or worktree scope, in a file that configuration includes, or through the environment; and core.fsmonitor set at those scopes. The same settings in the user's or the system's git configuration are the machine owner's own setup and are not checked. The settings also set "onFailure": "block", so a hook that cannot start or times out blocks too.
# Allowlist: the matcher is only a hint, so the script reads the command itself. Every word git in the command must start a shape it can prove: `git`, then only `-C <dir>` or `--no-pager`, then a plain subcommand word. A command that mentions commit and holds any other git shape (a redirection, any other option, a quoted or built subcommand) blocks, and so does one that holds a dashed git program (a word whose name starts with git- followed by a letter, with or without a path or quotes, such as $(git --exec-path)/git-commit). A commit is placed in three plain forms only: `git commit`, `git -C <dir> commit`, and `cd <dir> && git commit` (or `;`), with nothing else before the commit in the same command, since a command there would run after the checks.
# What it is not: this hook catches mistakes, not a determined bypass. Out of its reach: a subcommand or program name built at run time (such as co$()mmit), a script written by another tool, a git alias defined before the command, other commands that create commits (merge, cherry-pick, revert, rebase, am, pull, stash), commands run by tools other than Bash, a key or token split across several string parts, and hooks, hook commands, and fsmonitor set in the user's or the system's git configuration (a relative core.hooksPath there would resolve inside each repository and is not checked either). Where an indirect form shows in the command text (eval, xargs, a shell's -c with git and commit, commit-tree, update-ref, an alias set with -c or git config, in any letter case, a dashed git program), the hook blocks it. The push deny rules in .claude/settings.json also match command text only and are not a security boundary. The gates that bind are the required CI check on pull requests and the ruleset on main (ADR 0047 item 1, layer 3).

input=$(cat)
# Bash 5.2 replaces an & in the replacement of ${var//pattern/replacement} with the match unless this is off. Older versions lack the option.
shopt -u patsub_replacement 2>/dev/null
# String operations work byte by byte: under a multibyte locale, bash 3.2 counts characters from the start of the string at every step.
export LC_ALL=C

block() {
  echo "Commit blocked: $1" >&2
  exit 2
}

if ! command -v jq >/dev/null 2>&1; then
  case "$input" in
    *commit*) block "the commit hook needs jq to read its input. Install jq, then commit again." ;;
  esac
  exit 0
fi

cmd=$(printf '%s' "$input" | jq -r '.tool_input.command // empty' 2>/dev/null) || block "the hook cannot read its input as the JSON Claude Code sends."
nl=$'\n'
tab=$'\t'
sq="'"
# Written as octal escapes so that no hook file holds the characters it looks for.
emdash=$(printf '\342\200\224')
robot=$(printf '\360\237\244\226')

plain="Commit with one of the plain forms the hook can place: \`git commit\`, \`git -C <dir> commit\`, or \`cd <dir> && git commit\`, with one commit per command."

# Every check below needs the word commit, or a name of the indirect forms below, once line continuations, backslashes, and quotes are gone, so any other command is let through before the costlier reading.
case "$(printf '%s' "$cmd" | tr -d "\\\\\"'$nl" | tr 'A-Z' 'a-z')" in
  *commit* | *update-ref* | *alias*) ;;
  *) exit 0 ;;
esac

# Forms that reach a commit by a path this hook cannot read are blocked where they show in the text, with quotes and backslashes removed. The header says what stays out of reach.
q=$(printf '%s' "$cmd" | tr "$nl" ' ' | tr -d "\\\\\"'")
follow="Run \`git commit\` itself, in one of the plain forms. $plain"
moves_re='(^|[^[:alnum:]_.-])git[[:space:]]([^;&|]*[[:space:]])?(commit-tree|update-ref)([[:space:]]|$)'
alias_re='(^|[^[:alnum:]_.-])git[[:space:]][^;&|]*alias\.'
runner_re='(^|[^[:alnum:]_./-])(eval|xargs)([[:space:]]|$)|(^|[^[:alnum:]_./-])(ba|z|da|k)?sh[[:space:]]+(-[[:alnum:]-]+[[:space:]]+)*-[[:alpha:]]*c'
gitword_re='(^|[^[:alnum:]_.-])git([^[:alnum:]_.-]|$)'
commitword_re='(^|[^[:alnum:]_.-])commit([^[:alnum:]_.-]|$)'
if [[ "$q" =~ $moves_re ]]; then
  block "the command creates or moves a commit without \`git commit\` (\`commit-tree\` or \`update-ref\`), which the hook cannot follow. $follow"
fi
# Git section names are case-insensitive, so the alias check reads the command in lower case.
ql=$(printf '%s' "$q" | tr 'A-Z' 'a-z')
if [[ "$ql" =~ $alias_re ]]; then
  block "the command sets or uses a git alias, which the hook cannot follow. $follow"
fi
if [[ "$q" =~ $runner_re ]] && [[ "$q" =~ $gitword_re ]] && [[ "$q" =~ $commitword_re ]]; then
  block "the command runs git commit through eval, xargs, or a shell's -c, which the hook cannot follow. $follow"
fi
# A dashed git program, such as git-commit in git's exec path, runs a git command without the word git, so the allowlist below never sees it. Any word whose name starts with git- and a letter, after a path, a quote, or a substitution, blocks in a command that mentions commit anywhere, git-commit included.
dashed_re='(^|[[:space:];&|()<>/=`$])git-[a-z]'
case "$q" in
  *commit*)
    if [[ "$q" =~ $dashed_re ]]; then
      block "the command runs a dashed git program (a name such as git-commit, as in \$(git --exec-path)/git-commit), which the hook cannot follow, so it cannot prove what runs. $follow"
    fi
    ;;
esac

# Reads the command as the shell splits it, so a separator, a flag, or a directory change inside a message cannot mislead the reading below. Each quoted string, and each character escaped with a backslash, becomes a token QSTR<n>Q; the originals are kept for a quoted directory or message. A backslash before a newline is removed, joining the two lines, as the shell does outside single quotes. A comment is dropped. The body of a here-document whose delimiter is quoted is not expanded by the shell, so it runs nothing: it is skipped, its position is kept for a commit that reads its message from it, and its operator becomes <<QHDQ.
# The reading moves a position through the command and matches each pattern against a short window from that position, widened only while a token may run past it, so its cost grows with the length of the command, not its square.
plain_re="^[^\"$sq\\\\#<$nl]+"
dq_re="^\"([^\"\\\\]|\\\\.)*\""
sq_re="^${sq}[^${sq}]*${sq}"
hd_re="^<<(-?)[[:blank:]]*($sq([[:alnum:]_.-]+)$sq|\"([[:alnum:]_.-]+)\"|\\\\([[:alnum:]_.-]+))"
hd_open_re="^<<-?[[:blank:]]*([$sq\"\\\\]?[[:alnum:]_.-]*)$"
# The whole delimiter word, and the forms in which it is quoted as one piece. A word that mixes quoted and plain text, such as 'E'OF, ends the body at a line the reading above would not find.
hd_word_re='^<<-?[[:blank:]]*([^[:space:];&|<>()]+)'
hd_full_re="^($sq[[:alnum:]_.-]+$sq|\"[[:alnum:]_.-]+\"|\\\\[[:alnum:]_.-]+)$"
window=128
len=${#cmd}
pos=0
base=0
buf=${cmd:0:4096}
quoted=()
nq=0
bodies=()
stripped=0
parts=()
np=0
last=
# Start, end, and <<- flag of each here-document body, in the order the bodies appear.
hstart=()
hend=()
hdash=()
nh=0

add() {
  parts[np]=$1
  np=$((np + 1))
  last=${1: -1}
}

add_quoted() {
  quoted[nq]=$1
  add "QSTR${nq}Q"
  nq=$((nq + 1))
}

# Sets got to $2 bytes of the command from position $1. Bash 3.2 measures the whole string for each substring, so short reads come from a 4 KB slice that moves forward with the position.
take() {
  if [ "$1" -lt "$base" ] || { [ $(($1 + $2)) -gt $((base + 4096)) ] && [ $((base + 4096)) -lt "$len" ]; }; then
    if [ "$2" -gt 2048 ]; then
      got=${cmd:$1:$2}
      return
    fi
    base=$1
    buf=${cmd:base:4096}
  fi
  got=${buf:$1-base:$2}
}

# Matches $1 at pos, widening the window while the window ends inside the token, and sets m. With $2, a match that fills a cut window, or no match where the window is a prefix that $2 matches, widens it; without $2, a quoted string with no closing quote in a cut window does.
match_at() {
  local w=$window win
  while :; do
    take "$pos" "$w"
    win=$got
    if [[ "$win" =~ $1 ]]; then
      m=${BASH_REMATCH[0]}
      [ $((pos + w)) -lt "$len" ] && [ -n "$2" ] && [ "${#m}" -eq "${#win}" ] || return 0
    elif [ $((pos + w)) -ge "$len" ]; then
      return 1
    elif [ -n "$2" ] && ! [[ "$win" =~ $2 ]]; then
      return 1
    fi
    w=$((w * 2))
  done
}

# Sets eol to the position of the next newline at or after pos, or to len when there is none.
next_nl() {
  local w=$window win
  while :; do
    take "$pos" "$w"
    win=$got
    case "$win" in
      *"$nl"*)
        win=${win%%"$nl"*}
        eol=$((pos + ${#win}))
        return
        ;;
    esac
    if [ $((pos + w)) -ge "$len" ]; then
      eol=$len
      return
    fi
    w=$((w * 2))
  done
}

while [ "$pos" -lt "$len" ]; do
  take "$pos" 1
  c=$got
  case "$c" in
    "$sq" | \")
      if [ "$c" = "$sq" ]; then re=$sq_re; else re=$dq_re; fi
      if match_at "$re"; then
        add_quoted "$m"
        pos=$((pos + ${#m}))
        continue
      fi
      ;;
    \\ | '#' | '<' | "$nl") ;;
    *)
      take "$pos" "$window"
      [[ "$got" =~ $plain_re ]]
      m=${BASH_REMATCH[0]}
      add "$m"
      pos=$((pos + ${#m}))
      continue
      ;;
  esac
  pos=$((pos + 1))
  case "$c" in
    \\)
      take "$pos" 1
      e=$got
      pos=$((pos + 1))
      if [ "$e" != "$nl" ] && [ -n "$e" ]; then
        # An escaped letter or digit is the same character to the shell, so it stays plain text and `git c\ommit` reads as a commit.
        case "$e" in
          [[:alnum:]_]) add "$e" ;;
          "$sq") add_quoted "\"$e\"" ;;
          *) add_quoted "$sq$e$sq" ;;
        esac
      fi
      ;;
    '#')
      case "$last" in
        '' | [[:space:]\;\&\|\(\)\<\>])
          next_nl
          pos=$eol
          ;;
        *) add "$c" ;;
      esac
      ;;
    '<')
      take "$pos" 2
      if [ "$got" = "<<" ]; then
        add "<<<"
        pos=$((pos + 2))
      else
        pos=$((pos - 1))
        if match_at "$hd_word_re" "$hd_word_re"; then
          hw=${BASH_REMATCH[1]}
          case "$hw" in
            *[\"$sq\\]*) [[ "$hw" =~ $hd_full_re ]] || block "the here-document delimiter $hw mixes quoted and plain text, so the hook cannot tell where its body ends. Quote the whole delimiter, as in <<'EOF'." ;;
          esac
        fi
        if match_at "$hd_re" "$hd_open_re"; then
          # A body entry is 1 or 0, for <<- or <<, then the delimiter.
          bodies+=("${#BASH_REMATCH[1]}${BASH_REMATCH[3]}${BASH_REMATCH[4]}${BASH_REMATCH[5]}")
          pos=$((pos + ${#m}))
          add "<<QHDQ"
          stripped=$((stripped + 1))
        else
          pos=$((pos + 1))
          add "$c"
        fi
      fi
      ;;
    "$nl")
      add "$c"
      # Each pending here-document body ends at a line that holds only its delimiter, after leading tabs for <<-, or at the end of the command.
      for b in ${bodies[@]+"${bodies[@]}"}; do
        hstart[nh]=$pos
        hend[nh]=$len
        hdash[nh]=${b:0:1}
        while [ "$pos" -lt "$len" ]; do
          start=$pos
          next_nl
          take "$pos" $((eol - pos))
          line=$got
          pos=$((eol + 1))
          if [ "${b:0:1}" = 1 ]; then
            while [ "${line:0:1}" = "$tab" ]; do line=${line:1}; done
          fi
          if [ "$line" = "${b:1}" ]; then
            hend[nh]=$start
            break
          fi
        done
        nh=$((nh + 1))
      done
      bodies=()
      ;;
    *) add "$c" ;;
  esac
done
s=
[ "$np" -eq 0 ] || printf -v s '%s' "${parts[@]}"

# Patterns for a commit in text with quotes and backslashes removed, where the allowlist below cannot see it.
ws='[[:space:]]'
arg='[^[:space:];&|()`<>]+'
opt="(-C$ws+$arg|-c$ws+$arg|--(git-dir|work-tree|namespace|exec-path|config-env)$ws+$arg|--[[:alnum:]-]+(=$arg)?|-[[:alpha:]])"
commit_re="(^|[^[:alnum:]_.-])git($ws+$opt)*$ws+commit([[:space:];&|)\`<>]|$)"
loose_re="(^|[^[:alnum:]_.-])git($ws+-$arg($ws+[^-[:space:];&|()\`]$arg)?)*$ws+commit([[:space:];&|)\`<>]|$)"
# A git command name or separator built with shell expansion, such as git$x or git${IFS}commit.
gitvar_re='(^|[^[:alnum:]_.-])git\$|\$\{?IFS'
if [[ "$s" =~ $gitvar_re ]]; then
  block "the command builds a git command or its separators with shell expansion (\`git\$x\`, \`\$IFS\`), which only the shell can resolve. $plain"
fi
mover_re="(^|[^[:alnum:]_-])(pushd|popd)([^[:alnum:]_-]|$)|GIT_DIR=|GIT_WORK_TREE=|GIT_INDEX_FILE=|--git-dir|--work-tree"
if [[ "$s" =~ $mover_re ]]; then
  block "the command uses \`pushd\`, \`popd\`, \`GIT_DIR\`, \`GIT_WORK_TREE\`, \`GIT_INDEX_FILE\`, \`--git-dir\`, or \`--work-tree\`, which can move the commit to another repository or index. $plain"
fi

# The allowlist. Each word git must start one of these shapes: git, then only `-C <dir>` or `--no-pager`, then a plain subcommand word that starts with a letter (so a redirection such as 2>&1 is never read as one) and the end of that word; or git alone before a separator or the end. A git in any other shape leaves the command unproven.
gitword_re='(^|[^[:alnum:]_.-])git([^[:alnum:]_.-]|$)'
shape_re="^git(($ws+-C$ws+$arg|$ws+--no-pager)*)$ws+([[:alpha:]][[:alnum:]_.-]*)([[:space:];&|)\`<>]|$)"
bare_re='^git[[:space:]]*([;&|)]|$)'
commits=0
unproven=0
rest=$s
off=0
while [[ "$rest" =~ $gitword_re ]]; do
  m0=${BASH_REMATCH[0]}
  pre=${rest%%"$m0"*}
  lead1=${m0%%git*}
  at=$((off + ${#pre} + ${#lead1}))
  win=${s:at:1024}
  if [[ "$win" =~ $shape_re ]]; then
    if [ "${BASH_REMATCH[3]}" = commit ]; then
      commits=$((commits + 1))
      commit_at=$at
      match=${BASH_REMATCH[0]}
    fi
  elif ! [[ "$win" =~ $bare_re ]]; then
    unproven=1
  fi
  adv=$((${#pre} + ${#lead1} + 3))
  rest=${rest:adv}
  off=$((off + adv))
done
if [ "$unproven" -eq 1 ] && [[ "$q" =~ $commitword_re ]]; then
  block "the command runs git with something the hook does not accept between \`git\` and its subcommand (a redirection, an option other than \`-C <dir>\` or \`--no-pager\`, or a subcommand that is not a plain word), before \`commit\` or elsewhere in a command that mentions commit, so the hook cannot prove what runs. $plain"
fi
if [ "$commits" -eq 0 ]; then
  # Joins each backslash-newline and drops quotes and backslashes in one external pass, since a bash pattern substitution over the whole command is slow on bash 3.2.
  flat=$(printf '%s\n' "$cmd" | awk '{ if (sub(/\\$/, "")) printf "%s", $0; else print }' | tr -d "\"'\\\\")
  if [[ "$flat" =~ $commit_re ]] || [[ "$flat" =~ $loose_re ]]; then
    block "the command names a git commit only inside a quoted string, so the hook cannot tell where it runs. $plain Text that only mentions a commit goes in a file, for example with \`--body-file\`."
  fi
  exit 0
fi
[ "$commits" -eq 1 ] || block "the command holds more than one commit. $plain"
before=${s:0:commit_at}
after=${s:commit_at+${#match}}
lead=
# A subshell, written with ( or a backtick, can undo a `cd` before the commit runs.
case "$before" in
  *[\(\`]*) block "the command opens a subshell before the commit, which can undo a directory change. $plain" ;;
esac
# A command or process substitution anywhere in the command, a double-quoted string included, runs before git does and can change what git gets.
subst="the command holds a command or process substitution (\$(...), a backtick, <(...), or >(...)), a shell expansion that runs before git, so the hook cannot know what git gets. Put text that holds \$( or a backtick in single quotes, or write the message to a file and commit with \`-F <file>\`; run any other command on its own first. $plain"
bs='\'
case "$s" in
  *'$('* | *'`'* | *'<('* | *'>('*) block "$subst" ;;
esac
i=0
while [ "$i" -lt "$nq" ]; do
  case "${quoted[i]}" in
    \"*)
      # Inside double quotes, \$ and \` are literal, so they are removed before the test.
      qq=${quoted[i]}
      qq=${qq//"$bs$bs"/}
      qq=${qq//"$bs\$"/}
      qq=${qq//"$bs\`"/}
      case "$qq" in *'$('* | *'`'*) block "$subst" ;; esac
      ;;
  esac
  i=$((i + 1))
done

# Decodes the inside of a double-quoted string into dq, or fails when the shell would expand it.
decode_dq() {
  local t=$1 run n
  dq=
  while [ -n "$t" ]; do
    run=${t%%[\$\`\\]*}
    dq=$dq$run
    t=${t:${#run}}
    case "$t" in
      '') ;;
      \\*)
        n=${t:1:1}
        case "$n" in
          \$ | \` | \" | \\) dq=$dq$n ;;
          "$nl") ;;
          *) dq=$dq\\$n ;;
        esac
        t=${t:2}
        ;;
      *) return 1 ;;
    esac
  done
}

# Sets rw to the text the shell passes for word $1, a mix of plain text and QSTR<n>Q tokens, or fails for a word only the shell can expand: a variable, a command substitution, $'...', a glob, a brace, or a leading tilde.
resolve_word() {
  local w=$1 i q part
  rw=
  while [ -n "$w" ]; do
    case "$w" in
      QSTR*)
        i=${w#QSTR}
        i=${i%%Q*}
        case "$i" in '' | *[!0-9]*) return 1 ;; esac
        [ "$i" -lt "$nq" ] || return 1
        w=${w#QSTR"$i"Q}
        q=${quoted[i]}
        case "$q" in
          "$sq"*) rw=$rw${q:1:${#q}-2} ;;
          *)
            decode_dq "${q:1:${#q}-2}" || return 1
            rw=$rw$dq
            ;;
        esac
        ;;
      *)
        part=${w%%QSTR*}
        w=${w:${#part}}
        case "$part" in *[\$\`\*\?\[\]\{\}~]*) return 1 ;; esac
        rw=$rw$part
        ;;
    esac
  done
}

# Joins a directory written in the command onto $dir. Fails for a directory that only the shell can expand.
join_dir() {
  case "$1" in
    QSTR*Q)
      i=${1#QSTR}
      i=${i%Q}
      case "$i" in '' | *[!0-9]*) return 1 ;; esac
      d=${quoted[i]}
      case "$d" in \"*[\$\`]*) return 1 ;; esac
      d=${d:1:${#d}-2}
      ;;
    *QSTR* | *'$'* | *'`'* | '~'[!/]*) return 1 ;;
    '~') d=$HOME ;;
    \~/*) d=$HOME/${1#\~/} ;;
    *) d=$1 ;;
  esac
  case "$d" in
    /*) dir=$d ;;
    *) dir=$dir/$d ;;
  esac
}

# The commit runs in the input cwd, moved by each `cd <dir> &&` or `cd <dir>;` that starts the command or follows an earlier such `cd`, then by each `git -C <dir>`, as git applies them. Any other `cd` blocks, including one after `|`, `||`, or `&&`, which may not run in the shell that commits.
dir=$(printf '%s' "$input" | jq -r '.cwd // empty') || block "the hook cannot read its input as the JSON Claude Code sends."
[ -n "$dir" ] || block "the hook input has no cwd, so the repository the commit targets is unknown."
cd_re="^[[:space:]]*cd[[:blank:]]+($arg)[[:blank:]]*(&&|;)"
resolved=0
lead_text=$before
while [[ "$lead_text" =~ $cd_re ]]; do
  join_dir "${BASH_REMATCH[1]}" || block "the directory in \`cd ${BASH_REMATCH[1]}\` cannot be resolved without running the shell. Commit with a literal directory."
  resolved=$((resolved + 1))
  lead_text=${lead_text:${#BASH_REMATCH[0]}}
done
cd_word_re="(^|[^[:alnum:]_./-])cd([^[:alnum:]_./-]|$)"
words=0
rest=$s
while [[ "$rest" =~ $cd_word_re ]]; do
  words=$((words + 1))
  pre=${rest%%"${BASH_REMATCH[0]}"*}
  rest=${rest:${#pre}+${#BASH_REMATCH[0]}}
done
[ "$words" -eq "$resolved" ] || block "the command changes directory in a form the hook does not follow, such as \`cd\` before a newline or \`||\`, or after the commit. $plain"
# The hook runs before the whole command, so any other command before the commit would run after the checks and before git stores the tree.
[[ "$lead_text" =~ ^[[:space:]]*$ ]] || block "the command runs other text before the commit, which would run after the hook checked the tree and before git stores it. Run \`git add\`, \`cargo fmt\`, or anything else as its own command first, then commit. $plain"

# The global options between git and commit. Only -C <dir> and options that change no repository, configuration, or program are followed: -c and --config-env could turn signing off, and --exec-path could swap the programs git runs.
gopts=${match:${#lead}+3}
gopts=${gopts%commit*}
gval=0
set -f
for w in $gopts; do
  if [ "$gval" -eq 1 ]; then
    join_dir "$w" || block "the directory in \`git -C $w\` uses shell expansion and cannot be resolved without running the shell. Commit with a literal directory."
    gval=0
    continue
  fi
  case "$w" in
    -C) gval=1 ;;
    --no-pager) ;;
    *) block "the command passes \`$w\` to git before \`commit\`, which the hook does not follow; -c and --config-env can turn signing off. Set configuration with \`git config\` as its own command. $plain" ;;
  esac
done
set +f
root=$(git -C "$dir" rev-parse --show-toplevel 2>/dev/null) || block "$dir does not exist or is not in a git repository, so the checks cannot run. Commit from inside the repository."
cd "$root" || block "the hook cannot enter $root."

# Any program in a hooks folder the repository controls can run inside `git commit`, after this check, and change what it stores (pre-commit, prepare-commit-msg, commit-msg, post-commit, reference-transaction, post-index-change, post-rewrite, pre-auto-gc, and others). So the commit is blocked while any executable file other than a *.sample is in the repository's own hooks folder, or in a core.hooksPath set in the repository's or worktree's configuration (an included file and the environment count as the repository's). A core.hooksPath set in the user's or the system's git configuration is the machine owner's own setup and is not checked; that is a stated limit.
hooks_line=$(git config --show-scope --get core.hooksPath 2>/dev/null)
hooks_scope=${hooks_line%%"$tab"*}
hooks_path=${hooks_line#*"$tab"}
empty_path=0
[ -z "$hooks_line" ] || [ -n "$hooks_path" ] || empty_path=1
if [ -z "$hooks_line" ] || [ -z "$hooks_path" ]; then
  hooks=$(git rev-parse --git-path hooks) || block "the hook cannot find the git hooks folder of $root."
  case "$hooks" in /*) ;; *) hooks=$root/$hooks ;; esac
  # An empty core.hooksPath makes git look in the folder it runs in, so both that folder and the repository's own hooks folder are checked.
  common=$(git rev-parse --git-common-dir) || block "the hook cannot find the git folder of $root."
  case "$common" in /*) ;; *) common=$root/$common ;; esac
  hooks="$hooks$nl$common/hooks"
else
  case "$hooks_scope" in
    global | system) hooks= ;;
    *)
      case "$hooks_path" in
        '~/'*) hooks=$HOME/${hooks_path#\~/} ;;
        /*) hooks=$hooks_path ;;
        *) hooks=$root/$hooks_path ;;
      esac
      ;;
  esac
fi
while IFS= read -r hd; do
  [ -n "$hd" ] || continue
  for h in "$hd"/* "$hd"/.[!.]*; do
    [ -f "$h" ] && [ -x "$h" ] || continue
    case "$h" in *.sample) continue ;; esac
    if [ "$empty_path" -eq 1 ]; then
      block "core.hooksPath is set to an empty value, so git may run no hooks, but the hook still blocks while an executable git hook file, $h, is in a folder git could read hooks from (fail closed). Run \`git config --unset core.hooksPath\` and remove that file or make it not executable, then commit again."
    fi
    block "the repository has an executable git hook, $h, which can run inside \`git commit\` after this check and change what it stores. Remove it or make it not executable, then commit again."
  done
done <<EOF
$hooks
EOF
# A hook.<name>.command (with hook.<name>.event) defines a hook in configuration, which git runs inside the commit like a hook file. git reports keys with the section name in lower case, so Hook.X.command is found too. Every scope blocks except the user's and the system's.
while IFS= read -r line; do
  [ -n "$line" ] || continue
  case "${line%%"$tab"*}" in
    global | system) continue ;;
  esac
  key=${line#*"$tab"}
  key=${key%% *}
  block "the repository's configuration defines a git hook, $key, which runs inside \`git commit\` after this check and can change what it stores. Remove it with \`git config --unset $key\`, then commit again."
done <<EOF
$(git config --show-scope --get-regexp '^hook\..*\.command$' 2>/dev/null)
EOF
# core.fsmonitor names a program git runs while it reads the index, inside the commit.
fsm_line=$(git config --show-scope --get core.fsmonitor 2>/dev/null)
case "${fsm_line%%"$tab"*}" in
  '' | global | system) ;;
  *)
    case "$(printf '%s' "${fsm_line#*"$tab"}" | tr 'A-Z' 'a-z')" in
      '' | false | no | off | 0) ;;
      *) block "the repository's configuration sets core.fsmonitor, which runs inside \`git commit\` after this check. Unset it with \`git config --unset core.fsmonitor\`, then commit again." ;;
    esac
    ;;
esac

# The words after `commit`, up to the end of that command. Any word that is not an option or an option's value blocks, since it names paths. A redirection and its target are not words of the commit.
# The match ends at the character after commit, which may already be a redirection (`commit>/dev/null`). A redirection that names a descriptor (2>&1, >&2, <&0, &>file, >|file) holds an & or a | that does not end the command, so it is rewritten first: N>&M becomes N>QFDQM, and &> and >| become >.
segment=${match##*commit}$after
segment=$(printf '%s' "$segment" | sed -E 's/&>>?/ > /g; s/([0-9]*)([<>])&([0-9]+-?|-)/ \1\2QFDQ\3 /g; s/>&/ > /g; s/>\|/ > /g') || block "the hook failed to read the commit's options."
segment=${segment%%[;&|)\`"$nl"]*}
# A variable in an option or a redirection only the shell can resolve, and an unquoted one can split into more words.
case "$segment" in
  *'$'*) block "an option or a redirection of the commit uses shell expansion, which only the shell can resolve, so the hook cannot know what git gets. $plain" ;;
esac
# The hook reads past a here-document body only when the commit itself reads it, so a body that another command runs is never skipped unread.
# The removals run in sed: a bash pattern substitution with many matches is slow on bash 3.2. The segment holds no newline.
others=$(printf '%s' "$segment" | sed 's/<<QHDQ//g')
[ $(((${#segment} - ${#others}) / 6)) -eq "$stripped" ] || block "the command holds a here-document that the commit does not read, and the hook does not read its body. Run that command on its own. $plain"
# The shell expands a here-document whose delimiter is not quoted, so a command in its body would run before git stores the tree.
case "$(printf '%s' "$others" | sed 's/<<<//g')" in
  *'<<'*) block "the commit reads a here-document whose delimiter is not quoted, so the shell expands its body before git runs. Quote the delimiter, as in <<'EOF', or write the message to a file and commit with \`-F <file>\`." ;;
esac

cannot="the commit names paths, or uses an option that stores a tree other than the index (or, with -a, the tracked files as they are in the working tree), so the hook cannot build the tree the commit stores. Stage what the commit should hold with \`git add\`, then commit without paths, \`--\`, \`-i\`, \`-o\`, \`-p\`, \`--interactive\`, or \`--pathspec-from-file\`. $plain"
cannot_msg="so the hook cannot read the message the commit stores. Give the message with one \`-m\`, with \`-F <file>\`, or with \`-F -\` and a here-document whose delimiter is quoted."
long_values=" --message --file --author --date "
msg_values=" --reuse-message --reedit-message --fixup --squash --template --trailer --cleanup "
msg_flags=" --edit --allow-empty-message "
long_flags=" --all --signoff --no-signoff --amend --no-verify --verify --quiet --verbose --reset-author --allow-empty --no-edit --status --no-status --gpg-sign --no-gpg-sign --dry-run --untracked-files --no-post-rewrite --post-rewrite --short --branch --porcelain --long --null "
redirect_re="^[0-9]*(<<<|<<-?|>>|<|>)"
all=0
signoff=0
gpg=0
nogpg=0
msgs=0
kind=
msgword=
author=
has_author=0
unreadable=
value=
# Input redirections of the commit: plain here-documents on standard input, and every other kind (a file, a here-string, a duplicated descriptor, or a here-document on another descriptor). `-F -` is read from the here-document only when it is the one input of standard input.
stdin_docs=0
other_inputs=0

# Records the value $2 of the option $1. Only the message options keep theirs.
take_value() {
  case "$1" in
    -m | --message)
      msgs=$((msgs + 1))
      kind=m
      msgword=$2
      ;;
    -F | --file)
      msgs=$((msgs + 1))
      kind=F
      msgword=$2
      ;;
    --author)
      has_author=1
      author=$2
      ;;
  esac
}

set -f
for w in $segment; do
  if [ -n "$value" ]; then
    take_value "$value" "$w"
    value=
    continue
  fi
  if [[ "$w" =~ $redirect_re ]]; then
    case "$w" in
      '<<QHDQ') stdin_docs=$((stdin_docs + 1)) ;;
      *'<'*) other_inputs=$((other_inputs + 1)) ;;
    esac
    [ "$w" != "${BASH_REMATCH[0]}" ] || value=redirect
    continue
  fi
  case "$w" in
    \#*) break ;;
    --*=*)
      o=${w%%=*}
      case "$long_values--gpg-sign --untracked-files " in
        *" $o "*) take_value "$o" "${w#*=}" ;;
        *)
          case "$msg_values" in *" $o "*) unreadable=$o ;; *) block "$cannot" ;; esac
          ;;
      esac
      [ "$o" != --gpg-sign ] || gpg=1
      ;;
    --*)
      case "$long_values" in *" $w "*)
        value=$w
        continue
        ;;
      esac
      case "$msg_values" in *" $w "*)
        unreadable=$w
        value=skip
        continue
        ;;
      esac
      case "$msg_flags" in *" $w "*)
        unreadable=$w
        continue
        ;;
      esac
      case "$long_flags" in *" $w "*) ;; *) block "$cannot" ;; esac
      case "$w" in
        --all) all=1 ;;
        --signoff) signoff=1 ;;
        --no-signoff) signoff=0 ;;
        --gpg-sign) gpg=1 ;;
        --no-gpg-sign) nogpg=1 ;;
      esac
      ;;
    -?*)
      # A bundle of short options, such as -sam. After m or F, the rest of the word, or else the next word, is the message or its file; after c, C, or t, the same for a commit or template the hook cannot read; after S or u, the rest of the word is the value.
      flags=${w#-}
      while [ -n "$flags" ]; do
        c=${flags:0:1}
        flags=${flags:1}
        case "$c" in
          a) all=1 ;;
          s) signoff=1 ;;
          [nvqz]) ;;
          e) unreadable=-e ;;
          [mF])
            if [ -n "$flags" ]; then take_value "-$c" "$flags"; else value=-$c; fi
            break
            ;;
          [cCt])
            unreadable=-$c
            [ -n "$flags" ] || value=skip
            break
            ;;
          S)
            gpg=1
            break
            ;;
          u) break ;;
          *) block "$cannot" ;;
        esac
      done
      ;;
    *) block "$cannot" ;;
  esac
done
set +f
[ -z "$value" ] || [ "$value" = redirect ] || block "$cannot"

# (a) Sign-off and signing (AGENTS.md section 3 rule 6). The sign-off must come from -s; signing must stay on through commit.gpgsign or -S, since `main` requires signed commits (PD-97 (c)).
[ "$signoff" -eq 1 ] || block "the commit has no sign-off. Commit with \`git commit -s\` (AGENTS.md section 3 rule 6, PD-55)."
[ "$nogpg" -eq 0 ] || block "\`--no-gpg-sign\` turns off the cryptographic signing every commit carries (AGENTS.md section 3 rule 6, PD-97 (c)). Commit without it."
if [ "$gpg" -eq 0 ] && [ "$(git config --bool --get commit.gpgsign 2>/dev/null)" != true ]; then
  block "signing is off in $root: commit.gpgsign is not true and the commit has no -S, so it would carry no cryptographic signature (AGENTS.md section 3 rule 6, PD-97 (c)). Set up commit signing, or commit with -S."
fi

# (b) The message, read exactly as git will get it. A form that takes the message from an editor, another commit, or a template blocks, since the hook cannot see that text.
[ -z "$unreadable" ] || block "\`$unreadable\` takes the message from somewhere the hook does not see, $cannot_msg"
[ "$msgs" -gt 0 ] || block "the commit gives no message, so git would open an editor, $cannot_msg"
[ "$msgs" -eq 1 ] || block "the commit gives more than one message source, $cannot_msg"
resolve_word "$msgword" || block "the message or its file name uses shell expansion (a variable, a command, \$'...', a glob, a brace, or a tilde), which only the shell can resolve, $cannot_msg"
if [ "$kind" = m ]; then
  msg=$rw
elif [ "$rw" = - ]; then
  [ "$nh" -eq 1 ] && [ "$stdin_docs" -eq 1 ] && [ "$other_inputs" -eq 0 ] || block "\`-F -\` reads the message from standard input, $cannot_msg Give standard input as exactly one here-document and no other input redirection."
  msg=${cmd:${hstart[0]}:$((hend[0] - hstart[0]))}
  if [ "${hdash[0]}" = 1 ]; then
    msg=$(printf '%s\n' "$msg" | sed "s/^$tab*//") || block "the hook failed to read the here-document."
  fi
else
  case "$rw" in
    /*) f=$rw ;;
    *) f=$dir/$rw ;;
  esac
  [ -f "$f" ] && [ -r "$f" ] || block "the message file $rw is not a readable file in $dir, $cannot_msg"
  size=$(($(wc -c <"$f")))
  [ "$size" -le 65536 ] || block "the message file $rw is larger than 64 KB, $cannot_msg"
  msg=$(cat "$f") || block "the hook failed to read the message file $rw."
fi

# (d) Key and token patterns (AGENTS.md section 3 rule 4). A private key wrapped in base64 (as in a Kubernetes secret) is found by the base64 of "-----BEGIN" followed, at any of the three byte alignments, by the base64 of "PRIVATE KEY". Each prefix blocks only when the key material the format defines follows it: the full length in that format's alphabet. So a format name in the design documents (`AGE-SECRET-KEY-1`, `ghp_`, a PEM header) does not block, while a value of real length does. An age identity is Bech32 with the HRP AGE-SECRET-KEY- (X25519) or AGE-SECRET-KEY-PQ- (the ML-KEM-768 and X25519 hybrid) and 32 bytes of data, which is 58 characters after the separator 1 (C2SP age specification).
secret_res=(
  'AGE-SECRET-KEY-(PQ-)?1[02-9AC-HJ-NP-Z]{58}'
  'age-secret-key-(pq-)?1[02-9ac-hj-np-z]{58}'
  '(^|[^A-Za-z0-9])gh[pousr]_[A-Za-z0-9]{36}'
  'github_pat_[A-Za-z0-9]{22}_[A-Za-z0-9]{59}'
  '(^|[^A-Za-z0-9])(AKIA|ASIA)[A-Z0-9]{16}([^A-Za-z0-9]|$)'
  "[Aa][Ww][Ss]_?[Ss][Ee][Cc][Rr][Ee][Tt]_?([Aa][Cc][Cc][Ee][Ss][Ss]_?)?[Kk][Ee][Yy][\"$sq]?[[:space:]]*[:=]>?[[:space:]]*[\"$sq]?[A-Za-z0-9/+]{40}([^A-Za-z0-9/+]|\$)"
  '(^|[^A-Za-z0-9])xox[abposr]-[A-Za-z0-9-]{10,}'
  'xapp-[0-9]+-[A-Za-z0-9]+-[0-9]+-[A-Za-z0-9]{40,}'
  'hooks\.slack\.com/services/T[A-Za-z0-9_]+/B[A-Za-z0-9_]+/[A-Za-z0-9_]{20,}'
  '(^|[^A-Za-z0-9])[rs]k_live_[A-Za-z0-9]{24,}'
  '(^|[^A-Za-z0-9_-])sk-(ant-|proj-)?[A-Za-z0-9_-]{32,}'
  'AIza[0-9A-Za-z_-]{35}'
  'glpat-[A-Za-z0-9_-]{20}'
  '(^|[^A-Za-z0-9_])npm_[A-Za-z0-9]{36}'
  'pypi-AgEIcHlwaS5vcmc[A-Za-z0-9_-]{50,}'
  '(^|[^A-Za-z0-9_])hf_[A-Za-z0-9]{34}'
  'dckr_pat_[A-Za-z0-9_-]{27}'
  '(^|[^A-Za-z0-9])SG\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{43}'
  'LS0tLS1CRUdJTi[A-Za-z0-9+/]{0,60}(UFJJVkFURSBL|SVZBVEUgS0VZ|UklWQVRFIEtF)[A-Za-z0-9+/]{40,}'
)
secret_args=()
for r in "${secret_res[@]}"; do secret_args+=(-e "$r"); done
key_head_re='-----BEGIN ([A-Z0-9]+ )*PRIVATE KEY( BLOCK)?-----|PuTTY-User-Key-File-[0-9]+:'
# A PEM private key header or a PuTTY key file header blocks only with a body: a run of 40 or more base64 characters that mixes upper case, lower case, and digits, after the header on its line (as in a code string with \n) or on a later line before an END line, within 30 lines. The mix keeps a URL path or a hex digest in nearby prose from reading as a body.
pem_awk='
function body(s,   r) { while (match(s, /[A-Za-z0-9+\/]+/)) { r = substr(s, RSTART, RLENGTH); if (RLENGTH >= 40 && r ~ /[A-Z]/ && r ~ /[a-z]/ && r ~ /[0-9]/) return 1; s = substr(s, RSTART + RLENGTH) } return 0 }
left > 0 { if ($0 ~ /-----END /) left = 0; else { if (body($0)) { found = 1; exit } left-- } }
match($0, /-----BEGIN ([A-Z0-9]+ )*PRIVATE KEY( BLOCK)?-----|PuTTY-User-Key-File-[0-9]+:/) { if (body(substr($0, RSTART + RLENGTH))) { found = 1; exit } left = 30 }
END { exit !found }'
# A private key wrapped in base64 and then wrapped over several lines: lines that hold only base64 are joined, and the joined text blocks when the base64 of "-----BEGIN" is followed, within the header, by the base64 of "PRIVATE KEY" at any byte alignment, and the run of base64 goes on for at least 100 characters. A base64 certificate, which is public, does not block.
b64_head=LS0tLS1CRUdJTi
b64_awk='
function run(s) { if (match(s, /^[A-Za-z0-9+\/]+/)) return RLENGTH; return 0 }
function check(s,   i, w) {
  i = index(s, "LS0tLS1CRUdJTi")
  while (i > 0) {
    s = substr(s, i); w = substr(s, 1, 140)
    if ((index(w, "UFJJVkFURSBL") || index(w, "SVZBVEUgS0VZ") || index(w, "UklWQVRFIEtF")) && run(s) >= 100) return 1
    s = substr(s, 2); i = index(s, "LS0tLS1CRUdJTi")
  }
  return 0
}
{ line = $0; sub(/^[[:space:]]+/, "", line); sub(/[[:space:]]+$/, "", line) }
line ~ /^[A-Za-z0-9+\/]+=*$/ { joined = joined line; next }
{ if (check(joined) || check($0)) { found = 1; exit } joined = "" }
END { if (check(joined)) found = 1; exit !found }'

if [ "$has_author" -eq 1 ]; then
  resolve_word "$author" || block "the author uses shell expansion, which only the shell can resolve, so the hook cannot check it."
  case "$(printf '%s' "$rw" | tr 'A-Z' 'a-z')" in
    *noreply@anthropic.com* | *"$robot"*) block "the author is an attribution to a tool. Commit as yourself, with no attribution (AGENTS.md section 3 rule 6)." ;;
  esac
fi
lc=$(printf '%s' "$msg" | tr 'A-Z' 'a-z')
case "$lc" in
  *co-authored-by* | *"generated with"* | *noreply@anthropic.com* | *"$robot"*)
    block "the commit message carries an attribution footer or marker. The message is a title line and the Signed-off-by trailer only, with no attribution (AGENTS.md section 3 rule 6)."
    ;;
esac
case "$msg" in
  *"$emdash"*) block "there is an em dash in the commit message. Use a colon, comma, semicolon, or period (AGENTS.md section 3 rule 7)." ;;
esac
if printf '%s\n' "$msg" | grep -E -q "${secret_args[@]}" || printf '%s\n' "$msg" | awk "$pem_awk" || printf '%s\n' "$msg" | awk "$b64_awk"; then
  block "the commit message holds what looks like key or token material. Remove it; never put a secret in a commit (AGENTS.md section 3 rule 4)."
fi
# git cleans a message given with -m or -F, and no editor, by removing trailing whitespace and leading and trailing blank lines; lines that start with # are kept.
clean=$(printf '%s\n' "$msg" | awk '{ sub(/[[:space:]]+$/, ""); line[NR] = $0 } END { s = 1; while (s <= NR && line[s] == "") s++; e = NR; while (e >= s && line[e] == "") e--; for (i = s; i <= e; i++) print line[i] }') || block "the hook failed to read the commit message."
[ -n "$clean" ] || block "the commit message is empty. Give a title line."
title=${clean%%"$nl"*}
body=${clean:${#title}}
sob_re='^Signed-off-by: [^<>]+ <[^<>]+>$'
while IFS= read -r l; do
  [ -z "$l" ] || [[ "$l" =~ $sob_re ]] || block "the commit message is not a single title line: it has the line \"$l\". A commit message is one title line plus the Signed-off-by trailer that -s adds; the explanation goes in the pull request description (AGENTS.md section 3 rule 6)."
done <<EOF
$body
EOF

# The checks run on the tree the commit stores, read from a copy of the index. With -a, the tracked files are first added to the copy from the working tree, as `git commit -a` does; the objects that writes go to a temporary store that reads the real one as an alternate, so the repository is left as it was.
index=$(git rev-parse --git-path index) || block "the hook cannot find the index of $root."
case "$index" in /*) ;; *) index=$root/$index ;; esac
objects=$(git rev-parse --git-path objects) || block "the hook cannot find the object store of $root."
case "$objects" in /*) ;; *) objects=$root/$objects ;; esac
tmp=$(mktemp -d) || block "the hook cannot create a temporary folder."
trap 'rm -rf "$tmp"' EXIT
trap 'block "the hook was interrupted."' HUP INT TERM
tmp=$(cd "$tmp" && pwd -P) || block "the hook cannot enter its temporary folder."
mkdir "$tmp/objects" || block "the hook cannot create a temporary object store."
export GIT_INDEX_FILE=$tmp/index GIT_OBJECT_DIRECTORY=$tmp/objects GIT_ALTERNATE_OBJECT_DIRECTORIES=$objects
if [ -f "$index" ]; then
  cp "$index" "$tmp/index" || block "the hook cannot copy the index."
fi
if [ "$all" -eq 1 ]; then
  git add -u || block "\`git add -u\` on a copy of the index failed, so the hook cannot build the tree the commit stores."
fi
# The em dash and key scans read the raw staged blobs, listed from the index copy and read with `git cat-file`, with no checkout and no filter, so repository attributes (working-tree-encoding, clean and smudge filters, ident, eol), core.bigFileThreshold, and file names git quotes do not change what is read. A symbolic link's blob, its target, is read as text too. Every staged file is read, not only the changed ones, so a violation that reached the branch another way is caught at the next commit.
raw=$tmp/raw
mkdir "$raw" || block "the hook cannot create a temporary folder."
git ls-files -s -z >"$tmp/entries" || block "\`git ls-files\` failed, so the hook cannot read what the commit stores."
paths=()
n=0
while IFS= read -r -d '' e; do
  meta=${e%%"$tab"*}
  mode=${meta%% *}
  oid=${meta#* }
  oid=${oid%% *}
  case "$mode" in 100644 | 100755 | 120000) ;; *) continue ;; esac
  git cat-file blob "$oid" >"$raw/$n" || block "the hook cannot read the staged blob of ${e#*"$tab"}."
  paths[n]=${e#*"$tab"}
  n=$((n + 1))
done <"$tmp/entries"
has_cargo=0
if git cat-file -e :Cargo.toml 2>/dev/null; then
  has_cargo=1
  tree=$tmp/tree
  git checkout-index -a --ignore-skip-worktree-bits --prefix="$tree/" || block "\`git checkout-index\` failed, so the hook cannot build the tree the commit stores."
fi
unset GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES

# add_name <raw file>: records the staged path of a raw blob file.
names=
add_name() {
  i=${1##*/}
  names=$names${paths[i]}$nl
}

# (c) No em dash in a staged text blob (AGENTS.md section 3 rule 7). A blob is binary only when it holds a NUL byte, judged by its bytes alone.
grep -r -l -a --null -F -e "$emdash" "$raw" >"$tmp/dash"
[ "$?" -le 1 ] || block "\`grep\` failed, so the hook cannot read what the commit stores."
while IFS= read -r -d '' f; do
  if tr -d '\000' <"$f" | cmp -s - "$f"; then add_name "$f"; fi
done <"$tmp/dash"
[ -z "$names" ] || block "the commit stores an em dash in these files; use a colon, comma, semicolon, or period instead (AGENTS.md section 3 rule 7):
$(printf '%s' "$names" | head -n 20)"

# (d) No key or token material in any staged blob, binary blobs included. Only file names are reported, never the matching text.
grep -r -l -a --null -E "${secret_args[@]}" "$raw" >"$tmp/keys"
[ "$?" -le 1 ] || block "\`grep\` failed, so the hook cannot read what the commit stores."
grep -r -l -a --null -E -e "$key_head_re" "$raw" >"$tmp/heads"
[ "$?" -le 1 ] || block "\`grep\` failed, so the hook cannot read what the commit stores."
grep -r -l -a --null -F -e "$b64_head" "$raw" >"$tmp/b64"
[ "$?" -le 1 ] || block "\`grep\` failed, so the hook cannot read what the commit stores."
while IFS= read -r -d '' f; do add_name "$f"; done <"$tmp/keys"
while IFS= read -r -d '' f; do
  if awk "$pem_awk" "$f"; then add_name "$f"; fi
done <"$tmp/heads"
while IFS= read -r -d '' f; do
  if awk "$b64_awk" "$f"; then add_name "$f"; fi
done <"$tmp/b64"
[ -z "$names" ] || block "the commit stores what looks like key or token material in these files. Remove it and use a generated throwaway value marked as such in tests (AGENTS.md section 3 rule 4):
$(printf '%s' "$names" | sort -u | head -n 20)"

# (e) The Rust checks, only once the stored tree has a root Cargo.toml (the workspace arrives at M1). They build the exported tree, so the build sees exactly what the commit stores, in a temporary target folder that is removed with the rest; each commit check builds from scratch.
[ "$has_cargo" -eq 1 ] || exit 0
cd "$tree" || block "the hook cannot enter the exported tree."
export CARGO_TARGET_DIR=$tmp/target

# Paths in the output name the repository, not the temporary folder.
fail() {
  last=$(printf '%s\n' "$3" | tail -n 20)
  block "\`$1\` failed on the tree the commit stores, in $root. $2
Last lines of its output:
${last//"$tree"/$root}"
}

if ! out=$(cargo fmt --all --check 2>&1); then
  fail "cargo fmt --all --check" "Run \`cargo fmt --all\` as its own command, stage the result with \`git add\`, then commit again. If the output says a file does not exist, the commit does not store it: stage it with \`git add\`." "$out"
fi
if ! out=$(cargo check --workspace --all-targets --locked 2>&1); then
  fail "cargo check --workspace --all-targets --locked" "Fix the errors below, stage the fix with \`git add\`, then commit again." "$out"
fi
exit 0
