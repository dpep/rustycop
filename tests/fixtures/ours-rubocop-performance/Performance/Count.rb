#---
a.select { |b| b }.count
a.select(&:b).size
a.find_all { |b| b }.length
a.filter(&b).count
a.reject { |b| b }.count
a.reject(&:b).count
a.reject(&b).count
a.reject { |b| b; c }.count
a.reject { |b| b || c }.count
a.reject { }.count
a.select { }.count
a.select(1, &b).count
a.select.count
a.select { |b| b }.count { |c| c }
a.select { |b| b }.count(1)
a.select { _1 }.count
a.select(1) { |b| b }.count
a&.select { |b| b }&.count
a.select { |b| b }.count do |c| c end
a.select { |b| b }.count { _1 }
select(&:b).count
a
  .select { |b| b }
  .count
a.reject { |b| b }
 # c
 .count
a.reject(&:b?)::count
a.reject(&method(:b)).count
a.select { |b| b }.to_a.count
