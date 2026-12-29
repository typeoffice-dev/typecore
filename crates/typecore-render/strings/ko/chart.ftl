# Display-unit names a chart axis shows beside its values (c:dispUnitsLbl, cx:unitsLabel).
# The key is `chart-unit-` and the ST_BuiltInUnit / ST_AxisUnit token.
chart-unit-hundreds = 백
chart-unit-thousands = 천
chart-unit-tenThousands = x 10000
chart-unit-hundredThousands = x 100000
chart-unit-millions = 백만
chart-unit-tenMillions = x 10000000
chart-unit-hundredMillions = x 100000000
chart-unit-billions = 10억
chart-unit-trillions = 조
# PowerPoint does not localize this name: Korean-interface PowerPoint 16.114 wrote it in English.
chart-unit-percentage = Percent
# The text of a chart title that states none (c:title without c:tx) and does not show its one series' name.
# TypeSlides's own wording; PowerPoint 16.114 shows the same words in the interface language.
chart-title = 차트 제목
# The name of a series that states none (c:ser without c:tx) in a legend or a data table.
# TypeSlides's own wording; PowerPoint 16.114 shows the same words in the interface language.
chart-series = 계열{ $number }
# The name of a trendline that states none (c:trendline without c:name) in a legend.
# The key is `chart-trendline-` and the ST_TrendlineType token.
chart-trendline-linear = 선형 ({ $series })
chart-trendline-exp = 지수 ({ $series })
chart-trendline-log = 로그 ({ $series })
chart-trendline-poly = 다항식 ({ $series })
chart-trendline-power = 거듭제곱 ({ $series })
chart-trendline-movingAvg = { $period } 구간의 이동 평균 ({ $series })
