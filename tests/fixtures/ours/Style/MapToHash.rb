#--- {"source": "a.map { |b| [b, 1] }.to_h\na.collect { |(b, c)| [c, b] }.to_h\na.map { |(b, *c)| [b, c] }.to_h\na.map { |((b, c), d)| [b, c] }.to_h\na.map(&:b).to_h\na&.map { _1 }&.to_h\na.map { it }&.to_h\na.map { |b| b }.to_h { |c| c }\na.map(&b).to_h\na.map(1, &:b).to_h\nmap { |b| b }.to_h\n"}
#--- {"source": "a.map do |(b, c)|\n  [b, c]\nend.to_h\na\n  .map { |b, c| [b, c] }\n  .to_h\n  .b\na.map { }.to_h(1)\na.map.to_h\na.map { } # b\n  .to_h\na::map { }.to_h\n"}
#--- {"source": "a.map(&:b)::to_h\na.map(&\"b\").to_h\na.map(&:b).to_h(&:c)\na.map { |(b), c| b }.to_h\n"}
