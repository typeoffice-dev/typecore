# Display-unit names a chart axis shows beside its values (c:dispUnitsLbl, cx:unitsLabel).
# The key is `chart-unit-` and the ST_BuiltInUnit / ST_AxisUnit token.
chart-unit-hundreds = Hundreds
chart-unit-thousands = Thousands
chart-unit-tenThousands = 10000
chart-unit-hundredThousands = 100000
chart-unit-millions = Millions
chart-unit-tenMillions = 10000000
chart-unit-hundredMillions = 100000000
chart-unit-billions = Billions
chart-unit-trillions = Trillions
# PowerPoint does not localize this name: Korean-interface PowerPoint 16.114 wrote it in English.
chart-unit-percentage = Percent
# The text of a chart title that states none (c:title without c:tx) and does not show its one series' name.
# TypeSlides's own wording; PowerPoint 16.114 shows the same words in the interface language.
chart-title = Chart Title
# The name of a series that states none (c:ser without c:tx) in a legend or a data table.
# TypeSlides's own wording; PowerPoint 16.114 shows the same words in the interface language.
chart-series = Series{ $number }
# The name of a trendline that states none (c:trendline without c:name) in a legend.
# The key is `chart-trendline-` and the ST_TrendlineType token.
chart-trendline-linear = Linear ({ $series })
chart-trendline-exp = Expon. ({ $series })
chart-trendline-log = Log. ({ $series })
chart-trendline-poly = Poly. ({ $series })
chart-trendline-power = Power ({ $series })
chart-trendline-movingAvg = { $period } per. Mov. Avg. ({ $series })
