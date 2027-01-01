#---
def m
  foo(<<~E) rescue nil
    text
  E
end
#---
foo rescue <<~E
  text
E
#---
x = (foo rescue (bar rescue nil))
