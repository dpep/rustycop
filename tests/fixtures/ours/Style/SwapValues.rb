#---
tmp = a; a = b; b = tmp
#---
foo do
  tmp = A::B
  A::B = ::C
  ::C = tmp
end
#---
tmp = a
a = b # why
b = tmp
