#--- {"source": "a.fetch(1, 2) { 3 }\na.fetch(1, 2) { _1 }\na.fetch(1, 2) { it }\na&.fetch(1, 2) { }\nArray.new(1, 2) { }\n::Array.new 1, 2 do end\nArray&.new(1, 2) { }\n"}
#--- {"source": "fetch(1, 2) { }\na.fetch(1, b: 2) { }\na.fetch(1, { b: 2 }) { }\na.fetch(1) { }\na.fetch(1, 2, 3) { }\na.fetch(1, 2, &b)\na.fetch(1, 2)\nA::Array.new(1, 2) { }\n"}
#--- {"source": "a.fetch(1, 2) { b.fetch(3) }\na.fetch(1, 2) { fetch(3) }\na.fetch(1, 2) { b.new }\nfetch(1, 2) { b.fetch(3) }\na.fetch(1, 2) { b.fetch(3, 4) { 5 } }\n"}
#--- {"source": "a.fetch(1, # a\n  2) { }\na.fetch(*b, *c) { }\na.fetch(b, **c) { }\na.fetch(1, [<<~A]) { }\n  a\nA\n"}
#--- {"source": "Rails.cache.fetch(1, 2) { }\nRails.cache.fetch(1, 2) { a.fetch(1) }\na.fetch(1, 2) { Rails.cache.fetch(1) }\nRails.cache(1).fetch(1, 2) { }\n", "config": {"AllowedReceivers": ["Rails.cache"]}}
