#--- {"source": "a.reject(&:nil?)\na&.reject!(&:nil?)\nreject(&:nil?)\na.select(&:nil?)\na.reject(1, &:nil?)\na.grep_v(nil)\na.grep_v(::NilClass)\na.grep_v(A::NilClass)\na.grep_v(nil) { }\n"}
#--- {"source": "a.reject { |x| x.nil? }\na.reject { |x| x&.nil? }\na.reject { |x, y| y.nil? }\na.reject { |x, y| x.nil? }\na.select { |x| !x.nil? }\na.filter! { |x| not x.nil? }\na.select { |x| x.nil? }\na.reject { |x| !x.nil? }\na.reject { |x| y.nil? }\na.reject { |*x| x.nil? }\na.reject { _1.nil? }\na.reject { _2.nil? }\na.select { !_1.nil? }\na.reject { it.nil? }\na.select { !it.nil? }\na.reject(1) { |x| x.nil? }\n"}
#--- {"source": "a.to_enum.reject(&:nil?)\na.lazy.reject { |x|\n  x.nil?\n}\n"}
#--- {"source": "a.to_enum.reject(&:nil?)\na.lazy.reject(&:nil?)\nlazy.reject(&:nil?)\na.lazy.b.reject(&:nil?)\n", "ruby": "3.0"}
#--- {"source": "a.filter { |x| !x.nil? }\na.select { |x| !x.nil? }\n", "ruby": "2.5"}
#--- {"source": "a.reject(&:nil?)\na.b.reject(&:nil?)\nA.b.reject(&:nil?)\nb.reject(&:nil?)\n", "config": {"AllowedReceivers": ["a", "A.b"]}}
