"""Deterministic Slovak demo books for Demo s.r.o.: opening from 2024, full 2025, Q1 2026."""
from dataclasses import dataclass, field
from datetime import date
from decimal import Decimal, ROUND_HALF_UP

C = Decimal("0.01")


def m(v) -> Decimal:
    return Decimal(v).quantize(C, rounding=ROUND_HALF_UP)


# number, name, class (A/P/N/V or None), side
CHART = [
    ("022", "Samostatné hnuteľné veci a súbory", "A", "debit"),
    ("022001", "Dielenské zariadenie", "A", "debit"),
    ("022002", "Služobné vozidlo", "A", "debit"),
    ("082", "Oprávky k samostatným hnuteľným veciam", "A", "credit"),
    ("082001", "Oprávky – dielenské zariadenie", "A", "credit"),
    ("082002", "Oprávky – služobné vozidlo", "A", "credit"),
    ("132", "Tovar na sklade a v predajniach", "A", "debit"),
    ("132001", "Náhradné diely", "A", "debit"),
    ("132002", "Montážne súpravy", "A", "debit"),
    ("211", "Pokladnica", "A", "debit"),
    ("211001", "Pokladňa – prevádzka", "A", "debit"),
    ("221", "Bankové účty", "A", "debit"),
    ("221001", "Bežný účet", "A", "debit"),
    ("221002", "Rezervný účet", "A", "debit"),
    ("311", "Odberatelia", "A", "debit"),
    ("311001", "Stavby Horák s.r.o.", "A", "debit"),
    ("311002", "Kúrenie Novák", "A", "debit"),
    ("311003", "Bytové družstvo Lipa", "A", "debit"),
    ("311004", "Hotel Pod Hradom", "A", "debit"),
    ("321", "Dodávatelia", "P", "credit"),
    ("321001", "Materiál Kováč s.r.o.", "P", "credit"),
    ("321002", "Mestská energetika", "P", "credit"),
    ("321003", "Prenájom priestorov Vrba", "P", "credit"),
    ("321004", "Veľkoobchod dielov Tomeš", "P", "credit"),
    ("331", "Zamestnanci", "P", "credit"),
    ("331001", "Zamestnanci – mzdy", "P", "credit"),
    ("336", "Zúčtovanie s orgánmi sociálneho a zdravotného poistenia", "P", "credit"),
    ("336001", "Sociálna poisťovňa", "P", "credit"),
    ("336002", "Zdravotné poisťovne", "P", "credit"),
    ("341", "Daň z príjmov", "P", "credit"),
    ("341001", "Daň z príjmov právnických osôb", "P", "credit"),
    ("342", "Ostatné priame dane", "P", "credit"),
    ("342001", "Preddavky na daň zo závislej činnosti", "P", "credit"),
    ("343", "Daň z pridanej hodnoty", None, "either"),
    ("343001", "DPH na vstupe", "A", "debit"),
    ("343002", "DPH na výstupe", "P", "credit"),
    ("343003", "DPH – zúčtovanie s daňovým úradom", "P", "credit"),
    ("381", "Náklady budúcich období", "A", "debit"),
    ("381001", "Poistenie vozidla", "A", "debit"),
    ("411", "Základné imanie", "P", "credit"),
    ("411001", "Základné imanie – vklad spoločníka", "P", "credit"),
    ("421", "Zákonný rezervný fond", "P", "credit"),
    ("421001", "Zákonný rezervný fond", "P", "credit"),
    ("428", "Nerozdelený zisk minulých rokov", "P", "credit"),
    ("428001", "Nerozdelený zisk minulých rokov", "P", "credit"),
    ("431", "Výsledok hospodárenia v schvaľovaní", "P", "either"),
    ("431001", "Výsledok hospodárenia v schvaľovaní", "P", "either"),
    ("501", "Spotreba materiálu", "N", "debit"),
    ("501001", "Materiál – dielňa", "N", "debit"),
    ("501002", "Materiál – kancelária", "N", "debit"),
    ("502", "Spotreba energie", "N", "debit"),
    ("502001", "Elektrina", "N", "debit"),
    ("504", "Predaný tovar", "N", "debit"),
    ("504001", "Predané náhradné diely", "N", "debit"),
    ("504002", "Predané montážne súpravy", "N", "debit"),
    ("518", "Ostatné služby", "N", "debit"),
    ("518001", "Nájomné", "N", "debit"),
    ("521", "Mzdové náklady", "N", "debit"),
    ("521001", "Mzdy", "N", "debit"),
    ("524", "Zákonné sociálne poistenie", "N", "debit"),
    ("524001", "Odvody zamestnávateľa", "N", "debit"),
    ("548", "Ostatné náklady na hospodársku činnosť", "N", "debit"),
    ("548001", "Poistenie", "N", "debit"),
    ("551", "Odpisy dlhodobého nehmotného a hmotného majetku", "N", "debit"),
    ("551001", "Odpisy", "N", "debit"),
    ("568", "Ostatné finančné náklady", "N", "debit"),
    ("568001", "Bankové poplatky", "N", "debit"),
    ("591", "Splatná daň z príjmov", "N", "debit"),
    ("591001", "Splatná daň z príjmov", "N", "debit"),
    ("602", "Tržby z predaja služieb", "V", "credit"),
    ("602001", "Servis a opravy", "V", "credit"),
    ("602002", "Montáže", "V", "credit"),
    ("604", "Tržby za tovar", "V", "credit"),
    ("604001", "Predaj náhradných dielov", "V", "credit"),
    ("604002", "Predaj montážnych súprav", "V", "credit"),
    ("662", "Úroky", "V", "credit"),
    ("662001", "Úroky z bankových účtov", "V", "credit"),
    ("701", "Začiatočný účet súvahový", None, "either"),
    ("702", "Konečný účet súvahový", None, "either"),
    ("710", "Účet ziskov a strát", None, "either"),
]
CLASS = {n: c for n, _, c, _ in CHART}

CUSTOMERS = ["311001", "311002", "311003", "311004"]
SERVICE_BASE = [Decimal(2400), Decimal(1900), Decimal(3100), Decimal(1600)]
SUPPLIER_MATERIAL, SUPPLIER_ENERGY, SUPPLIER_RENT, SUPPLIER_GOODS = "321001", "321002", "321003", "321004"
VAT = Decimal("0.23")
BOOKS = {"ZS": "Začiatočné stavy", "VF": "Vydané faktúry", "DF": "Prijaté faktúry", "BV": "Bankové výpisy",
         "PD": "Pokladničné doklady", "MZ": "Mzdy", "ID": "Interné doklady"}


@dataclass
class Journal:
    name: str
    day: date
    description: str
    lines: list = field(default_factory=list)  # (side, account, amount)

    def check(self):
        total = sum((a if s == "D" else -a) for s, a_, a in [(s, acc, amt) for s, acc, amt in self.lines])
        assert total == 0, (self.name, total)
        assert len(self.name) <= 10


class Books:
    def __init__(self, year: int):
        self.year = year
        self.journals: list[Journal] = []
        self.seq: dict = {}

    def post(self, book, month, day, description, debits, credits):
        key = (book, month)
        self.seq[key] = self.seq.get(key, 0) + 1
        name = f"{book}{self.year % 100:02}{month:02}{self.seq[key]:03}"
        j = Journal(name, date(self.year, month, day), description,
                    [("D", a, m(v)) for a, v in debits if m(v)] + [("C", a, m(v)) for a, v in credits if m(v)])
        j.check()
        self.journals.append(j)
        return j


def balances(journals):
    out: dict[str, Decimal] = {}
    for j in journals:
        for side, acc, amt in j.lines:
            out[acc] = out.get(acc, Decimal(0)) + (amt if side == "D" else -amt)
    return out


def operations(b: Books, months, carried_unpaid=None):
    """Regular monthly operations. Returns unpaid December items for the next year."""
    y = b.year
    pending_vat = None
    for month in months:
        last = 31 if month in (1, 3, 5, 7, 8, 10, 12) else (30 if month != 2 else 28)
        # Purchases
        vat_in = Decimal(0)
        purchases = [
            (SUPPLIER_MATERIAL, "501001", Decimal(880) + month * 6, "Materiál Kováč s.r.o. – materiál do dielne"),
            (SUPPLIER_ENERGY, "502001", Decimal(240) + (abs(6 - month) * 9), "Mestská energetika – elektrina"),
            (SUPPLIER_RENT, "518001", Decimal(1100), "Prenájom priestorov Vrba – nájomné"),
        ]
        invoices = []
        for supplier, cost, net, text in purchases:
            tax = m(net * VAT)
            vat_in += tax
            invoices.append(b.post("DF", month, 5, f"{text} {month:02}/{y}",
                                   [(cost, net), ("343001", tax)], [(supplier, net + tax)]))
        goods = [("132001", Decimal(520) + month * 4), ("132002", Decimal(380))]
        tax = m(sum(v for _, v in goods) * VAT)
        vat_in += tax
        invoices.append(b.post("DF", month, 6, f"Veľkoobchod dielov Tomeš – tovar na sklad {month:02}/{y}",
                               goods + [("343001", tax)], [(SUPPLIER_GOODS, sum(v for _, v in goods) + tax)]))
        # Sales
        vat_out = Decimal(0)
        sales = []
        for i, customer in enumerate(CUSTOMERS):
            service = SERVICE_BASE[i] + month * 35
            parts = Decimal(150 + 40 * i)
            kits = Decimal(220 if i % 2 == 0 else 0)
            tax = m((service + parts + kits) * VAT)
            vat_out += tax
            account = "602001" if i % 2 else "602002"
            j = b.post("VF", month, 12 + i, f"Faktúra – servis a diely {month:02}/{y}",
                       [(customer, service + parts + kits + tax)],
                       [(account, service), ("604001", parts), ("604002", kits), ("343002", tax)])
            sales.append((customer, service + parts + kits + tax))
            b.post("ID", month, 12 + i, "Výdajka zo skladu k faktúre " + j.name,
                   [("504001", m(parts * Decimal("0.70"))), ("504002", m(kits * Decimal("0.70")))],
                   [("132001", m(parts * Decimal("0.70"))), ("132002", m(kits * Decimal("0.70")))])
        # Cash
        b.post("BV", month, 3, "Výber hotovosti do pokladne", [("211001", 300)], [("221001", 300)])
        b.post("PD", month, 8, "Kancelárske potreby – hotovosť", [("501002", 120), ("343001", "27.60")],
               [("211001", "147.60")])
        vat_in += Decimal("27.60")
        # Payroll
        b.post("MZ", month, last, f"Mzdy {month:02}/{y}",
               [("521001", 3900), ("524001", "1411.80")],
               [("331001", "2917.90"), ("336001", "1349.40"), ("336002", 585), ("342001", "459.50")])
        # Depreciation, bank fees, interest
        b.post("ID", month, last, f"Odpisy majetku {month:02}/{y}", [("551001", 700)],
               [("082001", 300), ("082002", 400)])
        b.post("BV", month, last, "Poplatky za vedenie účtu", [("568001", 12)], [("221001", 12)])
        b.post("BV", month, last, "Pripísané úroky – rezervný účet", [("221002", "2.50")], [("662001", "2.50")])
        # Payments: previous month payroll and VAT, this month's invoices
        if month > months[0] or carried_unpaid:
            prev = carried_unpaid if month == months[0] else None
            if prev is None:
                b.post("BV", month, 10, "Výplata miezd za predchádzajúci mesiac",
                       [("331001", "2917.90"), ("336001", "1349.40"), ("336002", 585), ("342001", "459.50")],
                       [("221001", "5311.80")])
            if pending_vat:
                b.post("BV", month, 25, "Úhrada DPH za predchádzajúci mesiac", [("343003", pending_vat)],
                       [("221001", pending_vat)])
        final = month == 12
        for j in invoices:
            supplier = next(a for s, a, _ in j.lines if s == "C")
            total = next(v for s, a, v in j.lines if s == "C")
            if not final or supplier == SUPPLIER_RENT:
                b.post("BV", month, 20, "Úhrada faktúry " + j.name, [(supplier, total)], [("221001", total)])
        for i, (customer, total) in enumerate(sales):
            if final and i == 2:
                continue  # Bytové družstvo Lipa: unpaid at year end
            paid = m(total / 2) if final and i == 1 else total
            if final and i == 3:
                continue  # Hotel Pod Hradom: unpaid
            b.post("BV", month, 26, f"Úhrada od odberateľa {customer}", [("221001", paid)], [(customer, paid)])
        if month == 11 and b.year == 2025:
            b.post("BV", month, 27, "Preplatok odberateľa Stavby Horák s.r.o.", [("221001", 100)],
                   [("311001", 100)])
        # VAT settlement
        payable = vat_out - vat_in
        b.post("ID", month, last, f"Zúčtovanie DPH {month:02}/{y}",
               [("343002", vat_out)], [("343001", vat_in), ("343003", payable)])
        pending_vat = payable
        # Insurance (prepaid July, amortised monthly)
        if b.year == 2025 and month == 7:
            b.post("BV", 7, 1, "Ročné poistenie vozidla 07/2025–06/2026", [("381001", 1200)], [("221001", 1200)])
        if (b.year == 2025 and month >= 7) or (b.year == 2026 and month <= 6):
            b.post("ID", month, last, "Časové rozlíšenie poistenia vozidla", [("548001", 100)], [("381001", 100)])
    return pending_vat


def year_2025():
    b = Books(2025)
    opening = {
        "022001": 18000, "082001": -6000, "022002": 24000, "082002": -9600,
        "132001": 3200, "132002": 2400, "211001": 850, "221001": 21450, "221002": 10000,
        "311001": 4920, "321001": -2214, "343003": -1180, "331001": -2917.90 + 0,
        "336001": -1349.40, "336002": -585, "342001": -459.50, "341001": -2100,
        "411001": -5000, "421001": -500,
    }
    opening = {k: m(v) for k, v in opening.items()}
    opening["428001"] = -sum(opening.values())
    b.post("ZS", 1, 1, "Otvorenie účtovných kníh k 1. 1. 2025",
           [(a, v) for a, v in opening.items() if v > 0] + [("701", -sum(v for v in opening.values() if v < 0))],
           [(a, -v) for a, v in opening.items() if v < 0] + [("701", sum(v for v in opening.values() if v > 0))])
    b.post("BV", 1, 10, "Výplata miezd 12/2024",
           [("331001", "2917.90"), ("336001", "1349.40"), ("336002", 585), ("342001", "459.50")], [("221001", "5311.80")])
    b.post("BV", 1, 15, "Úhrada faktúry dodávateľa z 12/2024", [("321001", 2214)], [("221001", 2214)])
    b.post("BV", 1, 25, "Úhrada DPH 12/2024", [("343003", 1180)], [("221001", 1180)])
    b.post("BV", 1, 18, "Úhrada od odberateľa – faktúra 12/2024", [("221001", 4920)], [("311001", 4920)])
    b.post("BV", 3, 31, "Úhrada dane z príjmov za rok 2024", [("341001", 2100)], [("221001", 2100)])
    operations(b, range(1, 13), carried_unpaid=True)
    bal = balances(b.journals)
    profit = -sum(v for a, v in bal.items() if CLASS.get(a) in ("N", "V"))
    tax = m(profit * Decimal("0.21"))
    b.post("ID", 12, 31, "Splatná daň z príjmov za rok 2025 (21 %)", [("591001", tax)], [("341001", tax)])
    return b, profit, tax


def year_2026(closing_2025: dict, tax_2025: Decimal, profit_after_tax: Decimal):
    b = Books(2026)
    # Settle the carried December 2025 items
    b.post("BV", 1, 10, "Výplata miezd 12/2025",
           [("331001", "2917.90"), ("336001", "1349.40"), ("336002", 585), ("342001", "459.50")], [("221001", "5311.80")])
    vat = closing_2025.get("343003", Decimal(0))
    b.post("BV", 1, 25, "Úhrada DPH 12/2025", [("343003", -vat)], [("221001", -vat)])
    for supplier in (SUPPLIER_MATERIAL, SUPPLIER_ENERGY, SUPPLIER_GOODS):
        owed = -closing_2025.get(supplier, Decimal(0))
        if owed:
            b.post("BV", 1, 15, "Úhrada faktúry z 12/2025", [(supplier, owed)], [("221001", owed)])
    for customer in ("311002", "311003", "311004"):
        due = closing_2025.get(customer, Decimal(0))
        if due:
            b.post("BV", 1, 20, "Úhrada pohľadávky z 12/2025", [("221001", due)], [(customer, due)])
    b.post("BV", 1, 12, "Vrátenie preplatku Stavby Horák s.r.o.", [("311001", 100)], [("221001", 100)])
    b.post("BV", 3, 31, "Úhrada dane z príjmov za rok 2025", [("341001", tax_2025)], [("221001", tax_2025)])
    b.post("ID", 3, 31, "Rozdelenie zisku 2025 podľa rozhodnutia valného zhromaždenia",
           [("431001", profit_after_tax)], [("428001", profit_after_tax)])
    operations(b, range(1, 4), carried_unpaid=True)
    return b
