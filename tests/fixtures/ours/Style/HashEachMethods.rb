#---
foo.keys.each { |k| k }
foo.values.each { |v| v }
foo&.keys&.each { |k| k }
foo&.values.each { |v| v }
foo.keys.each(&:bar)
foo.values.each(&:bar)
foo.keys.each(&bar)
foo.keys.each(1, &:bar)
foo.keys(1).each { |k| k }
foo.values_at.each { |k| k }
foo.keys.map { |k| k }
foo.keys.each
keys.each { |k| k }
keys.each(&:bar)
each { |k| k }
{a: 1}.keys.each { |k| k }
foo.bar.keys.each { |k| k }
foo.keys.each(1) { |k| k }
foo.keys.each { _1 }
foo.keys.each do |k|
  k
end
foo
  .keys
  .each { |k| k }
::Foo::keys::each { |k| k }
#---
# One of two is not read.
foo.each { |k, v| p k }
foo.each { |k, v| p v }
foo.each { |k, v| p k, v }
foo.each { |k, v| p 1 }
foo.each { |k, v| k }
foo.each { |k, v| v }
foo.each { |k, v| }
foo.each { |k| p 1 }
foo.each { |k, v, w| p k }
foo.each { |k, _v| p k }
foo.each { |_k, v| p v }
foo.each { |k, *v| p k }
foo.each { |*k, v| p v }
foo.each { |*k, v| p k }
foo.each { |k, (v, w)| p k }
foo.each { |k, (v, w)| p k, w }
foo.each { |k, (v, *w)| p k, w }
foo.each { |(k, v), w| p w }
foo.each { |k, v = 1| p k }
foo&.each { |k, v| p k }
foo.each(1) { |k, v| p k }
each { |k, v| p k }
foo.each { |k, v| p k; k = v }
foo.each do |k, v|
  p v
end
#---
# What is no hash, or changes.
[[1, 2]].each { |k, v| p k }
[[1, 2]].bar.each { |k, v| p k }
{a: 1}.each { |k, v| p k }
"a".each { |k, v| p k }
foo.to_a.each { |k, v| p k }
foo.assoc.each { |k, v| p k }
foo.chunk { 1 }.each { |k, v| p k }
foo.flatten.each { |k, v| p k }
foo.rassoc.each { |k, v| p k }
foo.sort.each { |k, v| p k }
foo.sort_by { 1 }.each { |k, v| p k }
foo.sorted.each { |k, v| p k }
foo.to_a.bar.each { |k, v| p k }
foo.each { |k, v| foo[k] = 1 }
foo.each { |k, v| bar[k] = 1 }
foo.bar.each { |k, v| foo[k] = 1 }
foo.bar.each { |k, v| foo.bar[k] = 1 }
foo.keys.each { |k| foo[k] = 1 }
to_a.each { |k, v| p k }
#--- {"config": {"AllowedReceivers": ["Thread.current", "foo", "A.b", "C"]}}
Thread.current.keys.each { |k| k }
Thread.main.keys.each { |k| k }
foo.keys.each { |k| k }
foo.bar.keys.each { |k| k }
bar.foo.keys.each { |k| k }
A.b.keys.each { |k| k }
A.b.c.keys.each { |k| k }
A.c.keys.each { |k| k }
C.keys.each { |k| k }
C.d.keys.each { |k| k }
foo.values.each(&:bar)
@foo.keys.each { |k| k }
#--- {"config": {"AllowedReceivers": []}}
Thread.current.keys.each { |k| k }
#---
# Methods other than `each`.
foo.keys.map(&:bar)
foo.values.select(&:bar)
foo.keys.each_slice(2) { |k| k }
