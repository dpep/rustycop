#---
a.map(&:b).compact
a.collect { |b| b }.compact
a.map { |b| b }.compact.c
a.map(&b).compact
a.map { _1 }.compact
a.map { }.compact
a.map(1, &:b).compact
a.map.compact
a.map { |b| b }.compact(1)
a&.map { |b| b }&.compact
map(&:b).compact
a
  .map { |b| b }
  .compact
a
  .map { |b| b }
  .compact
  .c
a
  .map { |b| b }
  .compact.c
a
  .map { |b| b }
  .compact # d
  &.c
a.map do |b|
  b
end.compact.c do |d|
  d
end
a.map { |b| b }.compact
  .c
d(
  a
    .map { |b| b }
    .compact
)
d.e(
  a
    .map { |b| b }
    .compact
)
a
  .map { |b| b }
  .compact[0]
a
  .map { |b| b }
  .compact +
  c
