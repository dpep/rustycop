#---
# The four forms, on what is known to be a hash.
{a: 1}.each_with_object({}) { |(k, v), h| h[k] = foo(v) }
Hash[{a: 1}.map { |k, v| [k, foo(v)] }]
{a: 1}.map { |k, v| [k, v.to_s] }.to_h
{a: 1}.to_h { |k, v| [k, v.to_s] }
#---
# What the value becomes. A hash without braces gets them.
{a: 1}.each_with_object({}) { |(k, v), h| h[k] = {b: v} }
{a: 1}.to_h { |k, v| [k, b: v] }
{a: 1}.to_h { |k, v| [k, {b: v}] }
{a: 1}.to_h { |k, v| [k, v] }
{a: 1}.to_h { |k, v| [k, foo] }
{a: 1}.to_h { |k, v| [k, k + v] }
{a: 1}.to_h { |k, v| [k.to_s, v] }
{a: 1}.to_h { |k, v| [v, v.to_s] }
{a: 1}.to_h { |k, v| [k, *foo(v)] }
{a: 1}.to_h { |k, v| [k, v, v.to_s] }
{a: 1}.each_with_object({}) { |(k, v), h| h[k] = h[v] }
{a: 1}.each_with_object({}) { |(k, v), h| h[v] = v.to_s }
#---
# What comes after the block.
{a: 1}.map { |k, v| [k, v.to_s] }.to_h.foo
{a: 1}.map { |k, v| [k, v.to_s] }.to_h do |k, v| [v, k] end
{a: 1}.map { |k, v| [k, v.to_s] }.to_h { |k, v| [v, k] }
{a: 1}.map do |k, v|
  [k, v.to_s]
end.to_h
x = {a: 1}
  .map { |k, v| [k, v.to_s] }
  .to_h
#--- {"ruby": "2.5"}
{a: 1}.to_h { |k, v| [k, v.to_s] }
{a: 1}.map { |k, v| [k, v.to_s] }.to_h
#--- {"ruby": "2.3"}
{a: 1}.map { |k, v| [k, v.to_s] }.to_h
#---
# What is kept is another variable, or the block writes somewhere else.
x = 1
i = {}
{a: 1}.each_with_object({}) { |(k, v), h| h[x] = v.to_s }
{a: 1}.to_h { |k, v| [x, v.to_s] }
{a: 1}.map { |k, v| [v, v.to_s] }.to_h
{a: 1}.each_with_object({}) { |(k, v), h| i[k] = v.to_s }
{a: 1}.each_with_object({}) { |(k, v), h| h.store(k, v.to_s) }
