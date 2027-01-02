#--- {"source": "a.to_f / b.to_f\na / b.to_f\na.to_f / b\n$1.to_f / b.to_f\na.to_f / $1.to_f\nRegexp.last_match(1).to_f / b.to_f\nRegexp.last_match.to_f / b.to_f\nto_f / to_f\na.to_f(1) / b.to_f\na&.to_f / b.to_f\n"}
#--- {"source": "a.to_f / b # c\n  .to_f\n"}
#--- {"source": "a.to_f /\n  # c\n  b.to_f\n"}
#--- {"source": "x = a\n  .to_f / (b + c).to_f\n"}
#--- {"source": "a / b.to_f\na.to_f / b\na.to_f / b.to_f\na.b(1) / (c).to_f\n", "config": {"EnforcedStyle": "left_coerce"}}
#--- {"source": "a / b.to_f\na.to_f / b\na.to_f / b.to_f\na # c\n  .to_f / b\n", "config": {"EnforcedStyle": "right_coerce"}}
#--- {"source": "a / b.to_f\na.to_f / b\na.to_f / b.to_f\na.to_f / (b + c)\na.to_f / (b + c).to_f\n1 / 2\n", "config": {"EnforcedStyle": "fdiv"}}
#--- {"source": "a.to_f / # c\n  b\n", "config": {"EnforcedStyle": "fdiv"}}
