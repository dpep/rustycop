#--- {"others": {"Style/CollectionMethods": {"PreferredMethods": {}}}}
a.select { |b| b }.first
a.find_all { |b| b }.last
a.filter(&:b).first
a.select { |b| b }[0]
a.select { |b| b }[-1]
a.select(&:b)[0]
a.select { |b| b }[1]
a.select { |b| b }.first(1)
a.select { }.first
a.select.first
a.select(1).first
a.select(1) { |b| b }.first
a.select(1, &b).first
a.select(&b).first(&c)
a.lazy.select { |b| b }.first
lazy.select { |b| b }.first
a&.select { |b| b }.first
a&.select { |b| b }[0]
a&.select(&:b).first
a.select { |b| b }&.first
a.select { _1 }.first
select { |b| b }.first
a.select { |b| b }.first { |c| c }
a.select do |b|
  b
end.first
a
  .select { |b| b }
  .last
a.select { |b| b }[0] = 1
a.select { |b| b }[0, 1]
#--- {"others": {"Style/CollectionMethods": {"PreferredMethods": {"detect": "find"}}}}
a.select { |b| b }.first
a.select { |b| b }.last
