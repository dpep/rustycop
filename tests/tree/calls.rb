puts
puts 1, *rest, key: :value, **options, &block
puts(1)
puts (1)
puts()
user.name
user&.name
user&.name&.first(2)
user::name
user.()
user.call
Kernel::puts 1
Integer("1")
user.name = "a"
user&.name = "a"
user.name=("a")
user.name = 1, 2
user.==(1)
list[0]
list[0, 1]
list[]
list[*rest]
list[0] = 1
list[0, 1] = 1, 2
list.[](0)
list.[]=(0, 1)
list&.[](0)
list[0] += 1
list[0] ||= 1
list[0] &&= 1
user.age += 1
user&.age ||= 1
user.age &&= 1
-number
+number
~number
-1
- 1
-2 ** 2
-1.5.abs
!flag
not flag
not(flag)
not()
!(a && b)
!!a
a != b
a !~ b
a =~ b
/(?<year>\d+)/ =~ date
/plain/ =~ date
/#{a}/ =~ date
a <=> b
a + b * c
a.+(b)
a.!
list.each { |item| item }
list.each do |item| item end
list&.each { |item| item }
list.each { }
list.each { || }
list.each { |a, | a }
list.each { |a, (b, *c), *, d: 1, e:, **f, &g| }
list.each { |a; b, c| }
list.each { |*| }
list.each { |**nil| }
list.each { _1 + _2 }
list.each { it + 1 }
list[0] { 1 }
list.map(&:name)
list.each_with_object([]) { |x, memo| memo << x; x }
puts [1, 2].map do |x| x end
return foo 1 do 2 end
-> { }
-> x, y { x }
->(x; y) { x; y }
-> do 1 end
-> { _1 }
-> { it }
lambda { |x| x }
-> { 1 }.call
loop { break }
loop { break 1, 2 }
loop { next 1 }
loop { redo }
super_method = 1
foo.bar.baz(1)
  .qux { 1 }
  .quux
foo !a, -1
defined? a
defined?(a)
defined?(a && b)
defined? (a)
defined?
(a)
__method__
p((1; 2))
p(())
foo.bar(1,
  2) { baz }
foo.lambda(1,
  2) { baz
}
