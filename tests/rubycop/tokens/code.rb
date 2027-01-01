# warn_indent: true
# first
class Foo::Bar < ::Baz # the class
  # a
  # b

  attr_reader :a, :b # readers
  # c
  def foo?(a, *b, c: 1, **d, &e) # the method
    # d
    return a -1 if b && !c || (d) # e

    x = y ? z : +1 # f
    x += -1.5
    x ||= - 2
    x = [1..2, (1...), (..3), 1_000, 0xff, 017, 1r, 2i, 1e3, +4, +5.0, -6, -a, +b, ~c]
    # g
  ensure # h
    nil # i
  end

  def -@ = super
  def !; end
  def foo=(a); end
  def `(a) = a
  # j
  # k
end
=begin
a block é
=end
foo.bar? if a # l
begin; a; end while b # m
# n
foo bar: 1 do |a; b| end
foo&.bar!(*a, **b, &c)
foo a do |x, (y, *z)| x end
while a do b end
-> { a }.()
->(a) do a end
puts (1), [2][0], { a: 1 }
foo { |a,| a } # o
  .bar # p
  # q
  .baz
@a, @@b, $c, D, e.f, g[1] = $1, $&, $!, __FILE__, __LINE__, __ENCODING__
alias $new $old
alias new old
undef old
a << b <=> c
c == d
d != e
e === f
f =~ g
g !~ h
i <= j
j > k
k < l >> m | n ^ o & p * q ** r / s % t
l >= m
not a and b or c
BEGIN { a }
END { b }
defined?(a) && foo(a)

# r
case a # s
# t
when 1 then 2 # u
else 3 # v
end # w
case a
in { b: Integer => c, **nil } if d then e
in [*, ^(f)] | nil then g
end
if a # x
  # y
  b
# z
elsif c
  # aa
else
  d # bb
end # cc
foo(
  # dd
  1, # ee
  # ff
)
zero? 
 \
# last
__END__
# not a comment
