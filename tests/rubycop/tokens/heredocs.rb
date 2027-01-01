foo(<<~A, 1, <<-'B') # after
  one
    é #{two} three
\tx

A
  b\
  c
  B
# c1
# c2

# c3
x = <<X # d
a #{<<Y + <<~Z} b \
c
y
Y
  z \
  zz
    y\
  z
Z
d
X
# e

<<`SH`
ls \
-l
SH
<<E
E
bar(<<~"F".strip, "#{<<G}", %w[a
  f
F
g
G
b]) do |a|
  # in
  <<~H
      #{a} x
    \ y

  H
end
"a #{<<I}
i
I
 b"
<<~K
  #{a # in k
    b}
K
