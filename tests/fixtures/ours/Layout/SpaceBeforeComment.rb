#---
a# b
a # c
a	# d
# e
  # f
a;# g
foo(# h
  1)# i
"a"# j
=begin
=end
<<~A# k
  b# c
A
#--- {"source":"# a"}
#--- {"source":"a\f# b\nc\u000b# d\n"}
#---
/a\
/#b
"a\
"#b
:"a\
"#b
#---
[:"a\
"]# b
