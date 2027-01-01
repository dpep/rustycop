#--- {"source": "(0..3)&.each { a }\n(-2...3).each do\n  é\nend\n(0..3).each { it }\n(0..3).each { _1 }\n(0..3).each { |;a| b }\n(0..3).each(1) { b }\n"}
#--- {"source": "((0..3)).each { a }\n(0..).each { a }\n(0.0..3).each { a }\n(b; 0..3).each { a }\n(0x1f..1_000).each {}\n"}
