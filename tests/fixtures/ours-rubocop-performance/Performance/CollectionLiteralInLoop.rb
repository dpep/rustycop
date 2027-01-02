#---
while a
  [1, 2].include?(b)
  { c: 1 }.key?(d)
  { c: 1 }.merge(d)
  { c: 1 }.merge!(d)
  [1, 2].push(3)
  [].map
  [1, e].map
  [1, [2, :f]].each { |g| g }
  {}.each
end
begin
  [1].max
end while a
until a do [1].max end
for a in [1, 2].map do [3].map end
loop { [1].max }
Kernel.loop { [1].max }
::Kernel.loop { [1].max }
a.loop { [1].max }
a.each { [1].max }
each { [1].max }
a.each { |b| [1].each { |c| [2].max } }
[1].each { [1].max }
[1].map { |a| a }.each { [1].max }
[1, 2].each { [1].max }
a&.each { [1].max }
a.each { [1]&.max }
a.each { _1; [1].max }
a.each { it; [1].max }
a.map([1].max)
a.foo { [1].max }
a.each(&b)
a.each { ['a', "b#{1}", 1..2, -1, nil].include?(c) }
#--- {"ruby": "3.4"}
a.each do |b|
  [1, 2].include?(b)
  [1, 2].include?(b.c)
  [1, 2].include?(b.c(1))
  [1, 2].include?(b&.c)
  [1, 2].include?(b.c&.d)
  [1, 2].include?(@b)
  [1, 2].include?(@@b)
  [1, 2].include?(self.b)
  [1, 2].include?('b')
  [1, 2].include?(c)
  [1, 2].include?(c(1))
  [1, 2].include?(:b)
  [1, 2].include?
  [1, 2].include?(b, c)
  [1, 2].member?(b)
  { d: 1 }.include?(b)
end
#--- {"config": {"MinSize": 2}}
a.each { [1].max; [1, 2].max; { b: 1 }.max; { b: 1, c: 2 }.max }
#---
loop(a) { [1].max }
loop a do [1].max end
