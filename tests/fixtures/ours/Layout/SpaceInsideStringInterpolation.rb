#---
"é#{ é }é"
"#{ é}#{é	}"
"#{ }#{  é  }"
"#{ é
}"
`é #{ é }`
:"é #{ é }"
/é #{ é }/
"é" "#{ é }"
<<~A
  é #{ é } #{ "#{ é }" }
A
%W[a#{ é }]
"é#{;}"
#--- {"config":{"EnforcedStyle":"space"}}
"é#{é}é"
"#{ é}#{é	}"
"#{}#{é
}"
<<~A
  é #{é} #{"#{é}"}
A
#--- {"why":"no token for what follows the first line, so `a` opens the interpolation"}
"\
#{a }#{a }"
#--- {"config":{"EnforcedStyle":"space"}}
<<~A
e\
#{}e\
#{b}e\
#{b + c}
A
