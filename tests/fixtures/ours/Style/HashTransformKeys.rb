#---
# The four forms, on what is known to be a hash.
{a: 1}.each_with_object({}) { |(k, v), h| h[foo(k)] = v }
Hash[{a: 1}.map { |k, v| [foo(k), v] }]
{a: 1}.map { |k, v| [k.to_s, v] }.to_h
{a: 1}.collect { |k, v| [k.to_s, v] }.to_h
{a: 1}.to_h { |k, v| [k.to_s, v] }
Hash[{a: 1}.collect { |k, v| [k.to_s, v] }]
::Hash[{a: 1}.map { |k, v| [foo(k), v] }]
#---
# What is known to be a hash.
foo.to_h.to_h { |k, v| [k.to_s, v] }
foo.to_hash.to_h { |k, v| [k.to_s, v] }
foo.merge(bar).to_h { |k, v| [k.to_s, v] }
foo.merge!(bar).to_h { |k, v| [k.to_s, v] }
foo.update(bar).to_h { |k, v| [k.to_s, v] }
foo.invert.to_h { |k, v| [k.to_s, v] }
foo.except(:a).to_h { |k, v| [k.to_s, v] }
foo.tally.to_h { |k, v| [k.to_s, v] }
foo.group_by { |x| x }.to_h { |k, v| [k.to_s, v] }
foo.to_h { |x| [x, x] }.to_h { |k, v| [k.to_s, v] }
foo.tally { |x| x }.to_h { |k, v| [k.to_s, v] }
foo.transform_keys { |x| x }.to_h { |k, v| [k.to_s, v] }
foo.transform_keys! { |x| x }.to_h { |k, v| [k.to_s, v] }
foo.transform_values { |x| x }.to_h { |k, v| [k.to_s, v] }
foo.transform_values! { |x| x }.to_h { |k, v| [k.to_s, v] }
foo.each_with_object({}) { |x, h| h[x] = 1 }.to_h { |k, v| [k.to_s, v] }
#---
# What isn't.
foo.to_h { |k, v| [k.to_s, v] }
foo.bar.to_h { |k, v| [k.to_s, v] }
to_h { |k, v| [k.to_s, v] }
[1].to_h { |k, v| [k.to_s, v] }
foo.map { |x| x }.to_h { |k, v| [k.to_s, v] }
foo.each_with_object([]) { |x, h| h[x] = 1 }.to_h { |k, v| [k.to_s, v] }
foo.each_with_object({a: 1}) { |x, h| h[x] = 1 }.to_h { |k, v| [k.to_s, v] }
foo.group_by(1) { |x| x }.to_h { |k, v| [k.to_s, v] }
foo&.to_h.to_h { |k, v| [k.to_s, v] }
foo&.to_h&.to_h { |k, v| [k.to_s, v] }
foo.to_h&.to_h { |k, v| [k.to_s, v] }
foo&.group_by { |x| x }.to_h { |k, v| [k.to_s, v] }
#---
# What the key becomes.
{a: 1}.to_h { |k, v| [k, v] }
{a: 1}.to_h { |k, v| [foo, v] }
{a: 1}.to_h { |k, v| [v, v] }
{a: 1}.to_h { |k, v| [k + v, v] }
{a: 1}.to_h { |k, v| [k.to_s, k] }
{a: 1}.to_h { |k, v| [k.to_s, v.to_s] }
{a: 1}.to_h { |k, v| [*k, v] }
{a: 1}.to_h { |k, v| [*foo(k), v] }
{a: 1}.to_h { |k, v| [k.to_s, v, 1] }
{a: 1}.to_h { |k, v| [k.to_s] }
{a: 1}.to_h { |k, v| foo(k) }
{a: 1}.to_h { |k, v| }
{a: 1}.to_h { |k, v| ["#{k}", v] }
{a: 1}.to_h { |k, v| [{b: k}, v] }
#---
# Other parameters, arguments and blocks.
{a: 1}.to_h { |k| [k.to_s, k] }
{a: 1}.to_h { |k, v, w| [k.to_s, v] }
{a: 1}.to_h { |k, *v| [k.to_s, v] }
{a: 1}.to_h { |*k, v| [k.to_s, v] }
{a: 1}.to_h { |k, v = 1| [k.to_s, v] }
{a: 1}.to_h { |(k, v)| [k.to_s, v] }
{a: 1}.to_h { [_1.to_s, _2] }
{a: 1}.to_h(1) { |k, v| [k.to_s, v] }
{a: 1}.map(1) { |k, v| [k.to_s, v] }.to_h
{a: 1}.map { |k, v| [k.to_s, v] }
{a: 1}.map { |k, v| [k.to_s, v] }.to_h(1)
{a: 1}.map { |k, v| [k.to_s, v] }.to_a
{a: 1}.map { |k, v| [k.to_s, v] }&.to_h
{a: 1}.map { |k, v| [k.to_s, v] }.to_h { |k, v| [v, k] }
{a: 1}.map { |k, v| [k.to_s, v] }.to_h do |k, v| [v, k] end
Foo[{a: 1}.map { |k, v| [k.to_s, v] }]
Hash[{a: 1}.map { |k, v| [k.to_s, v] }, 1]
Hash.new({a: 1}.map { |k, v| [k.to_s, v] })
#---
# `each_with_object`.
{a: 1}.each_with_object({}) { |(k, v), h| h[k.to_s] = v }
{a: 1}.each_with_object({b: 1}) { |(k, v), h| h[k.to_s] = v }
{a: 1}.each_with_object([]) { |(k, v), h| h[k.to_s] = v }
{a: 1}.each_with_object({}, 1) { |(k, v), h| h[k.to_s] = v }
{a: 1}.each_with_object({}) { |(k, v), h| h[h.size + k] = v }
{a: 1}.each_with_object({}) { |(k, v), h| h[foo(k, :h)] = v }
{a: 1}.each_with_object({}) { |(k, v), h| i[k.to_s] = v }
{a: 1}.each_with_object({}) { |(k, v), h| h.store(k.to_s, v) }
{a: 1}.each_with_object({}) { |(k, v), h| h[k.to_s, 1] = v }
{a: 1}.each_with_object({}) { |(k, v, w), h| h[k.to_s] = v }
{a: 1}.each_with_object({}) { |(k, *v), h| h[k.to_s] = v }
{a: 1}.each_with_object({}) { |k, h| h[k.to_s] = k }
{a: 1}.each_with_object({}) { |(k, v), *h| h[k.to_s] = v }
{a: 1}.each_with_object({}) { |(k, v), h| h&.[]=(k.to_s, v) }
{a: 1}.each_with_object({}) { |(k, v)| h[k.to_s] = v }
{a: 1}.each_with_object({}) do |(k, v), h|
  h[k.to_s] = v
end
#--- {"ruby": "2.5"}
{a: 1}.to_h { |k, v| [k.to_s, v] }
{a: 1}.map { |k, v| [k.to_s, v] }.to_h
{a: 1}.each_with_object({}) { |(k, v), h| h[k.to_s] = v }
#--- {"ruby": "2.4"}
{a: 1}.map { |k, v| [k.to_s, v] }.to_h
#---
# What the block writes to.
i = {}
{a: 1}.each_with_object({}) { |(k, v), h| i[k.to_s] = v }
{a: 1}.each_with_object({}) { |(k, v), h| @h[k.to_s] = v }
{a: 1}.each_with_object({}) { |(k, v), h| h.store(k.to_s, v) }
{a: 1}.each_with_object({}) { |(k, v), h| h.a[k.to_s] = v }
#---
# What is kept is another variable.
x = 1
{a: 1}.each_with_object({}) { |(k, v), h| h[k.to_s] = x }
{a: 1}.to_h { |k, v| [k.to_s, x] }
{a: 1}.map { |k, v| [k.to_s, k] }.to_h
