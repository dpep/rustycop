#--- {"source": "a.reverse.find { }\na.reverse_each.detect { }\na.reverse.find(&:b)\na.reverse.find(&b)\na.reverse.find(b)\na.reverse(1).find { }\na.reverse_each { }.find { }\nreverse&.find { }\na\n  .reverse\n  .find { }\na.reverse.find\na.reverse.find(1, &:b)\n", "ruby": "4.0"}
#--- {"source": "a.reverse.find { }\n", "ruby": "3.4"}
