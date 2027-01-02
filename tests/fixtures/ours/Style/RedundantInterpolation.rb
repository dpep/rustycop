#--- {"source": "\"#{a}\"\n\"#@a\"\n\"#$1\"\n\"#{$1}\"\n\"#{a + b}\"\n\"#{a b}\"\n\"#{a b, c do end}\"\n\"#{a; b}\"\n\"#{}\"\n%(#{a})\n%Q[#{a&.b}]\n"}
#--- {"source": "\"#{a}\" \"b\"\n%W[#{a} b]\n[\"#{a}\", b]\n{ \"#{a}\" => 1, \"#{b}\": 2 }\n`#{a}`\n\"#{a}b\"\n<<~B\n  #{a}\nB\n"}
#--- {"source": "def z\n while z do\n\"#{return}\"\n\"#{if a then return else break end}\"\n\"#{if a then return end}\"\n\"#{begin; next; rescue; retry; end}\"\n\"#{begin; next; rescue; b; end}\"\n\"#{begin; a; ensure; redo; end}\"\n\"#{(a; return)}\"\n\"#{begin; next; rescue A; b; else; c; end}\"\nend end\n"}
#--- {"source": "def z\n while z do\n\"#{a\n}\"\n\"#{\na}\"\n\"#{a # b\n}\"\n\"#{!a}\"\n\"#{a[1]}\"\n\"#{a.b = 1}\"\n\"#{yield}\"\n\"#{super}\"\n\"#{A}\"\n\"#{\"#{é}\"}\"\nend end\n"}
#--- {"source": "\"#{a => b}\"\n\"#{a in b}\"\n", "ruby": "3.3"}
#--- {"source": "\"#{1 in b}\"\n"}
