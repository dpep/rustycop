#---
'a'.dup
"a#{b}".dup
''.dup.b
String.new
String.new('a')
String.new("a#{b}")
String.new('a').b
String.new(a)
String.new('a', 1)
::String.new
String&.new
'a'&.dup
'a'.dup(1)
a('b'.dup)
a(String.new('b'))
a.b = 'c'.dup
<<~A.dup
  b
A
'a' 'b'.dup
String.new.dup
#--- {"ruby": "3.2"}
'a'.dup
"a#{b}".dup.c
#--- {"ruby": "3.3"}
'a'.dup
String.new
