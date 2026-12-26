# Reads a shell script and compares each word that stands where a command stands with the names
# in the variable "known". It runs nothing. The last line is "every command is known", or there
# is a line "not known: ..." for each other word, for each form of the shell that host.sh and
# guest.sh do not use, and for an argument that runs or deletes something, as far as the line
# below names it. Limit: any other command in an argument or in the text of a variable is not seen.
function refuse(what) { print "not known: " what; bad = 1 }
function open(type) {
    kind[++depth] = type; word[depth] = ""; command[depth] = 1
    pattern[depth] = target[depth] = subject[depth] = test[depth] = 0
}
function close_one() { if (depth > 1) depth--; else refuse("a closing sign") }
# Text in quotes and in ${ } belongs to a word of the shell text around it.
function add(part,  d) { for (d = depth; kind[d] != "("; d--); word[d] = word[d] part }
function end_word(  w) {
    w = word[depth]; word[depth] = ""
    if (w == "") return
    if (test[depth]) { if (w == "]]") test[depth] = 0 }
    else if (target[depth]) target[depth] = 0
    else if (pattern[depth]) { if (w == "esac") pattern[depth] = 0 }
    else if (subject[depth] == 1) subject[depth] = 2
    else if (subject[depth] == 2) { subject[depth] = 0; pattern[depth] = 1; if (w != "in") refuse("case") }
    else if (command[depth] && w !~ /^[A-Za-z_][A-Za-z0-9_]*[+]?=/ && w !~ /^(if|then|elif|else|fi|do|done|while|esac|!|[{]|[}])$/) {
        command[depth] = 0; words++
        subject[depth] = (w == "case"); test[depth] = (w == "[[")
        gsub(/["\\]/, "", w)
        if (w != "case" && w != "for" && !(w in listed)) refuse(w)
    }
}
BEGIN { n = split(known, names, " "); for (i = 1; i <= n; i++) listed[names[i]] = 1 }
!/^[ \t]*#/ && /(^|[^A-Za-z0-9-])-(exec|execdir|ok|okdir|delete)([^A-Za-z0-9-]|$)|system[ \t]*[(]|getline|[|][ \t]*"/ { refuse($0) }
{ text = text $0 "\n" }
END {
    open("(")
    for (i = 1; i <= length(text); i++) {
        c = substr(text, i, 1); two = substr(text, i, 2); type = kind[depth]
        if (c == "\\") { if (two != "\\\n") add(two); i++ }
        else if (c == "`") refuse(c)
        else if (match(substr(text, i, 20), /^[$][(][(][a-z]+ [+] 1[)][)]/)) { add("$"); i += RLENGTH - 1 }
        else if (two == "$(") { add(two); open("("); i++ }
        else if (two == "${") { add(two); open("{"); i++ }
        else if (c == "\"") { add(c); if (type == c) close_one(); else open(c) }
        else if (type == "\"") add(c)
        else if (c == "'") {
            if (type == "{") refuse("a quote in ${ }")
            add("\""); two = substr(text, i - 1, 1)
            while ((c = substr(text, ++i, 1)) != "'" && c != "") if (two == "$" && c == "\\") i++
        }
        else if (type == "{") { if (c == "}") close_one() }
        else if (type == "=") { if (c == ")") close_one() }
        else if (c == " " || c == "\t") end_word()
        else if (test[depth] && c != "\n") add(c)
        else if (c == "#" && word[depth] == "") i += index(substr(text, i), "\n") - 2
        else if (c == "(" && word[depth] ~ /=$/) open("=")
        else if (c == "(") { end_word(); if (!pattern[depth]) open(c) }
        else if (c == ")") { end_word(); if (pattern[depth]) pattern[depth] = 0; else close_one(); command[depth] = 1 }
        else if (c == "<" || c == ">") {
            if (word[depth] ~ /^[0-9]+$/) word[depth] = ""
            end_word(); target[depth] = 1
            if (two == "<<") { here = substr(text, i + 2, 40); sub(/^ */, "", here); sub(/[ \n;|&)].*/, "", here) }
            while (index("<>&|", substr(text, i + 1, 1))) i++
        }
        else if (index(";&|\n", c)) {
            if (c == "\n" && test[depth]) refuse("[[ on two lines")
            end_word()
            if (two == ";;") { pattern[depth] = 1; i++ } else command[depth] = 1
            if (c == "\n" && here != "") {
                quoted = gsub(/'/, "", here); rest = substr(text, i); n = index(rest, "\n" here "\n")
                if (!n || (!quoted && index(substr(rest, 1, n), "$("))) refuse("<<" here)
                i += n + length(here); here = ""
            }
        }
        else add(c)
    }
    if (depth != 1) refuse("a sign that is not closed")
    if (words && !bad) print "every command is known"
}
