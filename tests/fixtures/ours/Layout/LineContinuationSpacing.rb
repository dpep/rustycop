#---
é = 1\
  + 2
foo  \
  1
'a'	\
  'b'
#---
x = <<~A\
  a  \
  b
A
  'c'
# foo\
#---
x = `a  \
  b`
y = %w[a\
  b]
z = /a\
b/x
