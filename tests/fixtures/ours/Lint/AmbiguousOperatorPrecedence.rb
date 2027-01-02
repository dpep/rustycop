#--- {"source": "a + b * c ** d\na || b && c || d && e\na or b and c\na || (b && c)\na and b || c\n"}
#--- {"source": "a & b | c ^ d << 1 >> 2 - 3 % 4\na - b + c\n-a ** b * c\n!a && b || c\n"}
#--- {"source": "a.*(b) + c\na.* b + c\na * b == c\na&.*(b) + c\na + b.*(c)\n[a * b] + [c * d]\na(b * c) + d\n"}
#--- {"source": "a * b && c\na * b || c * d + e\na * b and c\na.+(b * c)\na&.+ b * c\n"}
#--- {"source": "a + b * c if d\na <<\n  b + c\n"}
#--- {"source": "a && b or c && d || e\na % b * c ** d ** e\n"}
