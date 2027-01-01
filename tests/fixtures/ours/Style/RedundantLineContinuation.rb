#---
foo
  .bar \

  .baz
#---
foo
  &.bar \

  &.baz
#---
x = <<~A \
  a \
  b
A
  'c'
#---
x = %w[a \
  b]
#---
é = foo(1, \
  2)
# foo(1, \
#---
foo 1 \
  do |x|
  x
end
